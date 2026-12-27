// 编辑器 IR 结构投影（v0.15.0 阶段 4；ADR-0068 修正）。
//
// 单轨化：唯一 IR 构建器（ir.ts）在解析后把 Lezer 树投影为纯数据节点树（本模块只定义
// 形状与查询，不接触解析器）。消费层（typography / markerHide / listIndent /
// markerSpace / linkCompletion / blockScan）只读投影，不得直接访问 `.tree`（R7 门禁）。
//
// 投影与 `@lezer/common` 的可见节点一一对应（默认 iterate 语义：跳过无子节点的匿名
// 包装、父指针指向最近非匿名祖先）。`resolveInner` 按 Lezer `resolveNode` 的判据
// 在投影上重放；等价性由 structureProjection.test.ts 逐位置 / 逐 side 差分锁定。

export interface StructNode {
  readonly name: string;
  readonly from: number;
  readonly to: number;
  readonly parent: StructNode | null;
  readonly firstChild: StructNode | null;
  readonly nextSibling: StructNode | null;
  readonly prevSibling: StructNode | null;
  /** 同 Lezer 的 SyntaxNodeRef：`.node` 返回自身（iterate 回调的 `ref.node` 形态）。 */
  readonly node: StructNode;
}

export interface StructureIterateSpec {
  enter?: (node: StructNode) => boolean | void;
  leave?: (node: StructNode) => void;
}

export interface StructureTree {
  readonly topNode: StructNode;
  /** 与 Lezer `Tree.iterate` 同语义：enter 返回 false 则不下钻也不调用 leave。 */
  iterate(spec: StructureIterateSpec): void;
  /** 与 Lezer `Tree.resolveInner(pos, side)` 同语义（side：-1 含止于 pos 的节点 / 0 双侧 / 1 含起于 pos 的节点）。 */
  resolveInner(pos: number, side?: number): StructNode;
}

/** 遍历回调节点可读的结构面（ParseTree 的 TreeCursor 与结构投影节点都满足）。 */
export interface WalkableNodeRef {
  readonly name: string;
  readonly from: number;
  readonly to: number;
  readonly firstChild: WalkableNodeRef | null;
  readonly nextSibling: WalkableNodeRef | null;
}

export interface WalkableNode {
  readonly name: string;
  readonly from: number;
  readonly to: number;
  /** iterate 回调的 `.node`（Lezer 为 SyntaxNode，投影为自身）。 */
  readonly node: WalkableNodeRef;
}

export interface WalkableTree<N extends WalkableNode = WalkableNode> {
  iterate(spec: { enter?: (node: N) => boolean | void }): void;
}

/** 投影构建期节点（链可变；离开构建器后按 StructNode 只读消费）。 */
class ProjectionNode implements StructNode {
  parent: StructNode | null = null;
  firstChild: StructNode | null = null;
  nextSibling: StructNode | null = null;
  prevSibling: StructNode | null = null;
  lastChild: StructNode | null = null;

  constructor(
    readonly name: string,
    readonly from: number,
    readonly to: number,
  ) {}

  get node(): StructNode {
    return this;
  }

  append(child: ProjectionNode): void {
    child.parent = this;
    child.prevSibling = this.lastChild;
    if (this.lastChild) (this.lastChild as ProjectionNode).nextSibling = child;
    else this.firstChild = child;
    this.lastChild = child;
  }
}

/**
 * 把按 DFS 顺序喂入的节点（name / from / to）组装为结构投影。
 *
 * 调用方（ir.ts / editorModel.ts 的投影入口）负责用 Lezer 的 iterate 驱动 enter/leave；
 * 本类不接触解析树，只做数据组装与查询。
 */
export class StructureProjectionBuilder {
  private root: ProjectionNode | null = null;
  private readonly stack: ProjectionNode[] = [];

  enter(name: string, from: number, to: number): void {
    const node = new ProjectionNode(name, from, to);
    const parent = this.stack.length > 0 ? this.stack[this.stack.length - 1] : null;
    if (parent) parent.append(node);
    else this.root = node;
    this.stack.push(node);
  }

  leave(): void {
    this.stack.pop();
  }

  /** 根节点缺席（空树）时避免返回 null：返回一个覆盖全空的 Document 占位。 */
  finish(length = 0): StructureTree {
    const top: StructNode = this.root ?? new ProjectionNode("Document", 0, length);
    return {
      topNode: top,
      iterate: (spec) => iterateNode(top, spec),
      resolveInner: (pos, side = 0) => resolveInnerNode(top, pos, side),
    };
  }
}

function iterateNode(node: StructNode, spec: StructureIterateSpec): void {
  if (spec.enter && spec.enter(node) === false) return;
  for (let c = node.firstChild; c; c = c.nextSibling) iterateNode(c, spec);
  if (spec.leave) spec.leave(node);
}

/** 与 Lezer `checkSide` 同判据（side：-1 / 0 / 1）。 */
function checkSide(side: number, pos: number, from: number, to: number): boolean {
  switch (side) {
    case -1:
      return to >= pos && from < pos;
    case 0:
      return from < pos && to > pos;
    case 1:
      return from <= pos && to > pos;
    default:
      return from < pos && to > pos;
  }
}

/**
 * 与 Lezer `resolveNode`（起始于 topNode）同语义：
 * 根不持有位置时返回根；否则逐层取第一个满足 checkSide 的子节点，直到无子可入。
 */
function resolveInnerNode(root: StructNode, pos: number, side: number): StructNode {
  let node = root;
  if (
    node.from === node.to ||
    (side < 1 ? node.from >= pos : node.from > pos) ||
    (side > -1 ? node.to <= pos : node.to < pos)
  ) {
    return node;
  }
  for (;;) {
    let next: StructNode | null = null;
    for (let c = node.firstChild; c; c = c.nextSibling) {
      if (checkSide(side, pos, c.from, c.to)) {
        next = c;
        break;
      }
    }
    if (!next) return node;
    node = next;
  }
}

/** 最近的名字匹配祖先（含自身）；没有返回 null。 */
export function selfOrAncestor(
  node: StructNode | null,
  names: ReadonlySet<string> | string,
): StructNode | null {
  const match = typeof names === "string" ? (n: string) => n === names : (n: string) => names.has(n);
  for (let a = node; a; a = a.parent) {
    if (match(a.name)) return a;
  }
  return null;
}

/** 自身或祖先是否落在任一名字集合内。 */
export function insideAny(node: StructNode | null, names: ReadonlySet<string>): boolean {
  return selfOrAncestor(node, names) !== null;
}
