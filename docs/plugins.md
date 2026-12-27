---
kind: contract
owner: skahanium
review_when: 插件条款增删改时（在 spec-history.md 登记）
---

# 插件契约

> 本文是**插件条款域的唯一契约**。[spec.md](spec.md) §3.2 与 §2.5 只保留指针与交叉反例；实现分期见 §10。

## 0. 职责与权威

- 插件的一切可观测行为（身份、manifest、启用与授权、能力网关、数据位置、命令、UI、运行时、安全模式）以本文为准；与本文冲突的实现视为缺陷。
- 本文只写**必须成立什么**，不写怎么实现；实现状态按 §10 的分期登记，未兑现的条款不得在别处声称已落地。
- 每条硬约束配反例。条款里的「必须 / 不得」是硬约束。
- 插件是可选能力：**零插件时宿主必须完整可用**（§8）。

## 1. 身份与 manifest

- 插件位于 vault 内 `plugins/<id>/`，清单文件固定为 `plugins/<id>/manifest.json`（UTF-8 JSON 对象）。反例：把清单放在 vault 外、放在 `.iris/` 下，或用 `plugin.json` / `manifest.yaml` 之类的别的名字。
- manifest 字段（wire 名固定，大小写敏感）：`id`（字符串）、`apiVersion`（整数）、`entry`（字符串）、`permissions`（字符串数组）、`networkAllow`（字符串数组，缺省为空数组）、`commands` / `renderers` / `slots` / `events`（声明数组，缺省为空数组）。**未知字段一律拒绝**。反例：manifest 带 `version` / `author` / `enabled` 等未登记字段仍被加载。
- `id` 是反向域名，且**必须满足命令 ID 前缀规则**（`crates/iris-core/src/commands.rs::is_valid_command_id`：首段全小写字母加数字，后续段以小写字母开头且仅含字母数字）。反例：`com.my-plugin.x`、`com.Example.plugin`、`my_plugin` 通过校验——它们无法作为 `<pluginId>.<命令>` 注册进命令表。
- `apiVersion` 恒为 `1`；其他值整插件拒绝。**语义冻结**（§11）：`apiVersion` 是插件声明所依赖的宿主 API 版本，不是插件自身的版本；演进规则见 §11。反例：`apiVersion: 2` 的插件被加载。
- `entry` 是相对 `plugins/<id>/` 的路径：不得逃逸出该目录、不得是符号链接、必须存在。扩展名约定为 `.js` / `.mjs`（M6-8C 加载）。反例：`entry: "../../../etc/passwd"` 或指向不存在的文件仍通过校验。
- `permissions` 的取值必须与内核 `Capability` 的 wire 名**逐字一致**：`fs-read` / `fs-write` / `network` / `ui:slot` / `editor:decorate` / `secure-storage`。未知取值整插件拒绝。反例：manifest 写 `fs_read` 或 `fs:read` 被当作 `fs-read` 接受。
- `networkAllow` 是 `network` 能力的**域名上限**：每项是精确主机名（小写 ASCII；标签 1–63 字符 `[a-z0-9-]`、不以 `-` 开头或结尾；总长 ≤253；允许 `xn--` punycode 标签），**不得**是 IP 字面量、不得含端口 / 路径 / scheme / userinfo / 通配符 `*`；重复项去重。`networkAllow` 非空但 `permissions` 不含 `network` → 整插件拒绝；`permissions` 含 `network` 而 `networkAllow` 为空 → 能力可被授权但**没有任何可访问域名**（fail-closed，等于没有网络）。反例：`*.example.com`、`https://api.example.com/v1`、`API.Example.com` 或 `192.0.2.1` 通过校验。
- 声明的字段形状（wire 名固定）：`commands[]` 是 `{id}`；`renderers[]` 是 `{id, info, match, caseSensitive, requires}`——`match` 只取 `exact` / `prefix`，`info` trim 后非空，`requires` 是能力值数组；`slots[]` 是 `{contributionId, slot, label, icon?}`（§6）。未知字段、未知取值一律整插件拒绝。反例：`renderers[]` 写 `match: "regex"`，或 `slots[]` 漏 `label`。
- 声明项的贡献 ID 一律落在 `<pluginId>.` 之下：`commands[].id`、`renderers[].id`、`slots[].contributionId`（以及任何其他贡献 ID）。反例：插件声明 `commands[].id = "export"`（无前缀）被注册。
- `events` 声明的是**订阅**内核已有事件（事件名与 [commands.md](commands.md) 事件表逐字一致，不带前缀）；插件**不贡献**新事件名。反例：manifest 订阅一个内核不存在的事件名，或声明要自己发一个新事件。
- **原子准入**：一个插件的任一校验失败 → 整插件拒绝，不留半加载状态（部分命令已注册、部分渲染器已准入）。反例：manifest 的 `renderers` 合法但 `entry` 缺失，宿主仍加载了它的命令。
- **冲突拒绝加载**：插件声明的 ID 与宿主内建项或其他已准入插件冲突（命令 ID、渲染器 ID 或其 info 匹配集合、插槽贡献 ID）→ 拒绝加载冲突方。反例：插件注册 info 为 `mermaid` 的渲染器遮蔽内建项。
- **贡献不能自证宿主身份**：贡献里的 owner / source 字段不能声明为宿主；写入者由宿主准入身份产生，不能由请求参数指定。反例：插件在声明里写 `owner: "host"` 后被当作内建项信任。
- **可达性逐条登记且不得为零能力命令**：插件能触达的每条公共命令都必须在宿主的可达性表里登记所需能力；不得出现「需要能力集合为空」的可达命令（否则等于无授权即可调用）。反例：把一条写命令登记为对插件开放但所需能力为空。

## 2. 启用与授权

- **启用**状态存 vault 根 `iris.yaml` 的 `plugins.enabled`（可审计、随 vault 迁移）；启用**不等于**授权。反例：把启用当作授权，启用即获得 manifest 声明的全部能力。
- `plugins.enabled` 必须同时接受内联 flow 列表与两种 block 序列写法（缩进 / 与键同缩进）；`plugins` 块的语法错误只让插件侧 fail-closed 并告警，**不得使整份注册表 malformed、不得清空 `types`**；重复项去重；非字符串项告警。反例：用户写 block 序列后插件被静默禁用且无任何告警；或写错 `plugins` 块导致类型化写入全部失效。
- **授权**存**宿主 app data**（不进 vault、不进 `.iris`）；键 = vault 身份 + pluginId + 能力；vault 身份取 canonical vault root 的稳定标识，移动 vault 即失效、需重新授权。反例：把授权写进 vault 的 `iris.yaml` 或 `.iris/plugins/<id>/`——授权会随文件同步泄漏到其他设备。
- 授权文件损坏或缺失 = **无授权**（fail-closed）并告警。反例：授权文件解析失败时沿用上一次内存里的能力集合。
- **effective = manifest ∩ grant ∩ enabled**，在**每一次网关调用现场计算**（重读授权与 `iris.yaml`）。反例：进程启动时算一次 effective 后长期缓存。
- **撤权 / 禁用在下一次网关调用前生效**，并取消该插件未提交的在途运行；不做热重载（撤权不重新加载插件代码）。反例：撤权后同一进程内的后续调用仍按旧授权放行。
- 能力集合**不得由宿主或插件伪造**：准入身份只能由内核按 `effective` 现场产生，请求参数与插件声明都不能指定能力。反例：宿主把请求里的 `capabilities` 字段直接当作准入能力。
- 拒绝原因是结构化的，词表固定为：`plugin_disabled` / `not_admitted`（manifest 缺失、无效或未通过准入）/ `command_not_public` / `command_not_exposed` / `capability_not_granted`；命令与渲染器共用同一词表。反例：manifest 无效时返回 `plugin_disabled`，让外壳无法区分「没启用」与「装了但坏了」。

## 3. 能力网关

- 权限**默认拒绝**：manifest 声明 ≠ 获得能力；敏感操作一律由宿主代理执行。反例：插件声明 `fs-write` 后直接调用内核写接口。
- 插件**不得**直接触文件系统、网络、密钥库或 Tauri API；文件访问一律经宿主代理。反例：插件运行时里 `import fs` 或直接 `invoke` Tauri 命令。
- `fs-read` 面 = vault 文档、文档列表、搜索、链接、插件自有数据；`fs-write` 面 = 公共写命令、`ext.<pluginId>` 命名空间、`plugins/<id>/data/`；导出等长任务需读 + 写。反例：`fs-read` 插件通过搜索接口拿到 `plugins/<other>/data/` 的内容。
- **方法面（`iris.call` 的方法名，大小写敏感）**：网关方法固定为下表这些，不进公共命令注册表、不是公共命令、不承诺可扩展；未知方法仍按 `INVALID_COMMAND` 拒绝。每条方法每次调用现场准入并按「能力」列要求 `fs-read` / `fs-write`，**缺能力在路径校验与 IO 之前拒绝**（错误带 `command` = 方法名、`capabilities` = 缺的能力）。反例：插件未获 `fs-write` 时 `fs.read` 仍可用，而 `data.write` 被拒且不留任何文件。

| 方法 | 参数 | 返回 | 能力 |
|---|---|---|---|
| `fs.read` | `path` | `{text, hash}` | `fs-read` |
| `fs.list` | `folder?`（省略 = 全库含子目录；`""` = 根层，与 `file_list` 逐字同口径） | `{entries, folders, warnings}`（`file_list` 形状） | `fs-read` |
| `fs.links` | `doc` | `LinkRecord[]` | `fs-read` |
| `fs.backlinks` | `doc`, `blockId?` | `LinkRecord[]` | `fs-read` |
| `ext.get` | `doc` | `{value, hash}`（键缺席 `value` 为 `null`） | `fs-read` |
| `ext.set` | `doc`, `value`, `expectedHash` | `{hash, written}` | `fs-write` |
| `ext.remove` | `doc`, `expectedHash` | `{hash, written}` | `fs-write` |
| `data.list` / `cache.list` | — | `{entries:[{path, size, mtimeMs}]}`（递归，仅普通文件） | `fs-read` |
| `data.read` / `cache.read` | `path` | `{text, hash}` | `fs-read` |
| `data.write` / `cache.write` | `path`, `text`, `expectedHash?` | `{hash}` | `fs-write` |
| `data.delete` / `cache.delete` | `path`, `expectedHash` | `{deleted: true}` | `fs-write` |
| `net.fetch` | `url`, `method?`（缺省 `GET`）, `headers?`（`[{name, value}]`）, `body?` | `{status, headers: [{name, value}], body, finalUrl, redirects}` | `network` |
| `secrets.get` | `key` | `{value}` | `secure-storage` |
| `secrets.set` | `key`, `value` | `{stored: true}` | `secure-storage` |
| `secrets.delete` | `key` | `{deleted: true}` | `secure-storage` |
| `secrets.list` | — | `{keys: string[]}`（**只含键名**） | `secure-storage` |

- **路径口径**：`fs.*` / `ext.*` 的路径是 vault 相对路径；`data.*` 相对 `plugins/<id>/data/`，`cache.*` 相对 `.iris/plugins/<id>/`——插件**不复述也不得寻址**别的插件（参数里的 `..`、绝对路径、空段、dot 中间目录、Windows 保留名与非法字符一律 `INVALID_PATH`）。反例：`data.read` 传 `../other/data/x` 读到另一个插件的数据。
- **文档范围**：`fs.read` 只接受扫描口径可见的文档——小写 `.md`、非顶层 `plugins/`、中间目录不以 `.` 开头且不是 `node_modules`、文件名不是 `._*` / `.DS_Store`；`fs.read` 的 `text` 与 `ext.get` 读到的文本沿用 `vault::read_doc` 口径（去 BOM、行尾归一为 LF），`hash` 始终是磁盘原始字节的 blake3（可直接作为 `expectedHash`）。`data` / `cache` 的字节**原样**存取（UTF-8，不做 BOM 与行尾归一）。反例：`fs.read` 读到一个 `.txt` 或顶层 `plugins/` 下的文件。
- **ext 值**：`ext.<pluginId>` 只收字符串、数、布尔、字符串数组；对象 / 嵌套数组 / `null` 一律 `INVALID_PROPERTY`（删除走 `ext.remove`）；坏 frontmatter、目标键重复出现或目标键 unsupported 一律 `INVALID_FRONTMATTER`（读与写同一套拒绝口径）。候选文本落盘前必须按 `ext.get` 的同一套解析**无损读回**——值无法原样读回（数组元素含 `,` / `[` / `{` / `]` / `}` 等 canonical flow 列表无法无损表示的形态）即 `INVALID_PROPERTY` 且不写盘。写只改自己的键，其余字节（含 BOM、行尾、其他 frontmatter 键）保持不变；文本不变则不写盘且 `written: false`。反例：`ext.set` 把别的插件的键一起重排或改成 `null`；或写入 `["a, b"]` 后 `ext.get` 读回 `["a", "b"]`，甚至把 frontmatter 写成解析错误。
- **写前提**：`ext.set` / `ext.remove` / `data.delete` / `cache.delete` 必须带 `expectedHash`；`data.write` / `cache.write` 省略 `expectedHash` 表示 must-not-exist（目标已存在 → `DOC_EXISTS`），给出则必须与当前磁盘原始字节的 blake3 一致（不符或目标消失 → `WRITE_CONFLICT`，`details.currentHash` 为当前 hash 或 `null`）。删除不存在的 data/cache 文件 → `NOT_FOUND`。反例：省略 `expectedHash` 的写覆盖了用户刚改的内容。
- **落盘与错误**：data / cache 的写走既有原子写（临时文件 + fsync + 提交前复检 + 失败清理），按需逐段建父目录且根 / 任一段 / 目标都不得是符号链接、目标必须是普通文件；data / cache 的写不触发索引、事件与 `after_write`（不进扫描、索引、搜索、链接）。错误映射：参数缺 / 错 → `INVALID_PARAMS`；越界 / 符号链接 / 非普通 / dot / 保留名 → `INVALID_PATH`；vault 文档不存在 → `DOC_NOT_FOUND`；data / cache 不存在 → `NOT_FOUND`；非 UTF-8 → `UNSUPPORTED_ENCODING`；条件不符 → `WRITE_CONFLICT`；只读 vault 下写 → `READ_ONLY`。反例：缓存写触发索引写入或留下半截临时文件。
- **网关错误码**：`net.*` / `secrets.*` 的错误经 `HostCallError` 回传，`reason` 只在准入拒绝时非空（§2 词表不变），其余用 `code` + `details`：network 为 `NETWORK_DENIED`（`details.reason` ∈ `host_not_allowed` / `scheme_not_https` / `port_not_allowed` / `address_blocked` / `redirect_denied` / `too_many_redirects` / `invalid_url`）、`NETWORK_TIMEOUT`、`NETWORK_TOO_LARGE`、`NETWORK_ERROR`（DNS / TLS / 传输）、`RATE_LIMITED`；secure-storage 为 `SECRET_NOT_FOUND`、`SECRET_TOO_LARGE`、`SECRET_INVALID_KEY`、`SECRET_LIMIT_REACHED`、`KEYCHAIN_UNAVAILABLE`；两者共用 `INVALID_PARAMS`、`UNAVAILABLE`、`CANCELLED`、`UNSUPPORTED_ENCODING`。反例：把「域名不在白名单」塞进 `PLUGIN_ACCESS_DENIED` 的 `reason`，让插件分不清「没授权」与「授权了但域名不允许」。
- **network（`net.fetch`）**：单一 HTTPS 网关，只放行 manifest `networkAllow` 里的**精确主机名**（请求 host 小写化并去掉末尾 `.` 后逐字相等，不支持子域通配）；仅 `https://`、仅端口 443（显式 `:443` 允许）、仅 HTTP/1.1；**不读环境代理**、无压缩、无 cookie jar；证书按 OS 信任库校验且不提供跳过开关。方法固定为 `GET` / `POST` / `PUT` / `PATCH` / `DELETE` / `HEAD`（`GET` / `HEAD` 带 `body` → `INVALID_PARAMS`）；请求头禁 `host` / `content-length` / `transfer-encoding` / `connection` / `upgrade` / `te` / `trailer` / 任何 `proxy-*`，其余允许。上限：URL ≤2048 B、请求体 ≤1 MiB、响应体 ≤8 MiB、请求头 ≤32 个（单值 ≤8 KiB、总 ≤32 KiB）、响应头 ≤64 个（总 ≤64 KiB）、连接 ≤5 s、总 ≤15 s（且不超过运行时期限）、重定向 ≤5 跳、每插件并发 ≤4、令牌桶 60 次/分钟（突发 10）。DNS 由网关**解析一次**并校验**全部**返回地址，通过后把已校验地址**钉住**给连接（SNI / `Host` 仍用原主机名）以阻断 rebinding；地址策略拒绝 IPv4 `0.0.0.0/8`、`127/8`、`10/8`、`172.16/12`、`192.168/16`、`169.254/16`（含 `169.254.169.254`）、`100.64/10`、`192.0.0/24`、`192.0.2/24`、`198.18/15`、`198.51.100/24`、`203.0.113/24`、`224/4`、`240/4`、`255.255.255.255`，以及 IPv6 `::/128`、`::1/128`、`fc00::/7`、`fe80::/10`、`ff00::/8`、`2001:db8::/32` 与按内嵌 IPv4 判定的 `::ffff:0:0/96`、`::/96`、`2002::/16`、`64:ff9b::/96`、`2001::/32`（任一地址不通过即整体拒绝）。重定向由网关**跟随并逐跳复检**（每跳重做 scheme / 端口 / 白名单 / DNS + 地址策略，不允许降级到 http、不允许跳出白名单；无 `Location` 或非 3xx 原样返回；`Location` 畸形即拒）。响应体必须严格 UTF-8（非 UTF-8 → `UNSUPPORTED_ENCODING`）；超限即 `NETWORK_TOO_LARGE`，不返回半截。审计只记插件 ID + host + 拒绝原因 + 状态码，绝不记 URL 查询串、请求 / 响应体。重定向跳的请求方法按 HTTP 语义处理：301 / 302 / 303 转为 `GET` 并丢弃请求体，307 / 308 保留方法与请求体；请求侧超限（URL / 请求体 / 请求头）同样是 `NETWORK_TOO_LARGE`，请求头被禁或形态非法是 `INVALID_PARAMS`；`NETWORK_DENIED` 的 `details` 带 `reason` 与 `host`；撤权 / 禁用 / 停用取消该插件在途的网络调用（在下一个检查点回 `CANCELLED`，不留半截响应）。反例：白名单域 302 到 `http://127.0.0.1` 后被放行；或先解析到公网 IP、连接时换成 `169.254.169.254`。
- **secure-storage（`secrets.*`）**：值只存 OS keychain（macOS Keychain / Windows Credential Manager；Linux 不作承诺）；service = `iris.vault.<vault 身份>`（canonical vault root 的 blake3 摘要，与授权同一身份口径）、account = `<pluginId>/<key>` → **按 vault + plugin 隔离**，插件不复述也不得寻址他人。**无文件回退**：值永不落文件，keychain 不可用 / 被拒即 `KEYCHAIN_UNAVAILABLE`；宿主 app data 只允许存**键名索引**（vault 身份 → pluginId → 键名，**不含值**），用于 `secrets.list` 与卸载清理，索引缺失 / 损坏时 `list` 返回空、清理跳过并告警。键 1–128 B、字符集 `[A-Za-z0-9._-]`、不以 `.` 开头；值非空 UTF-8 ≤64 KiB（空串 → `INVALID_PARAMS`，删除走 `secrets.delete`）；每插件键数 ≤256。**停用不清密钥**；卸载清理是宿主函数（`purge_plugin` / `purge_vault`），只删该插件 / 该 vault 的条目，**不得**触及他人。`secrets.*` 不要求 vault 可写（密钥与 vault 写无关）；vault 身份不可解析 → `UNAVAILABLE`。反例：密钥明文落进 `.iris/plugins/<id>/`；或卸载插件时清空整个 keychain 条目。
- 网络客户端依赖只允许出现在 `iris-plugin-host` 的能力网关内；`iris-core` 保持零网络。反例：内核直接依赖 HTTP 客户端。

## 4. 数据位置

- 用户数据只有两处，均为 vault 纯文本：frontmatter 顶层键 `ext.<pluginId>`，或 `plugins/<id>/` 下的文件。**不新增数据位置、不改磁盘契约**。反例：插件把自有数据写成顶层 `myKey`，或写进 `iris.yaml` 的 `types`。
- 缓存只允许落在 `.iris/plugins/<id>/`，且必须**可丢弃、可重建**。反例：把不可再生的插件状态写进 `.iris/`。
- 密钥只走宿主 secure-storage（§3），不进 vault、不进 `.iris`、不落文件。
- 插件数据**不进扫描、索引、搜索、链接与改链**：`plugins/` 顶层目录在扫描与监听的跳过集合内；文档命令（新建、保存、删除、改名、移动）不得作用于 `plugins/` 下的路径，插件自有数据只经能力网关读写；`plugins` 目录名不分大小写（大小写不敏感的文件系统上 `Plugins/` 就是同一目录）。反例：插件自带的 `.md` 出现在全文检索结果或反链面板里；或一条带 `fs-write` 的插件用 `doc.create` 把 `.md` 建进另一个插件的目录。
- `plugins/` **不出现在文件清单**（`file_list` 与 `fs.list` 都不含顶层 `plugins/`，目录名不分大小写）；插件数据只能经能力网关读写。反例：文件树里露出 `Plugins/` 下的附件或 `data/` 目录。

## 5. 命令

- 插件命令 ID 必须以 `<pluginId>.` 为前缀；加载后并入命令注册表；**只返回数据**（不产生宿主 UI 副作用）；插件之间不可互调。反例：插件命令直接 `execute` 另一个插件的命令。
- 插件**只能调用公共命令**，且只有冻结清单列出的 **8 条**对插件可达（§11）；**自 v0.14.0 起这些命令按 semver 兼容**（[ADR-0064](decisions.md)）。反例：把内部命令登记为对插件可达；或插件依赖未列入冻结清单的公共命令（如 `doc.rename`，`command_not_exposed`）。`doc.save` 是公共命令：带 `expectedHash` 的条件写对插件开放（`fs-write`）。
- 读走 `fs-read`；写命令走 `fs-write`，且必须带前置条件与 `Actor::Plugin`（写入可审计、可冲突检测）：改写或删除既有内容带 `expectedHash`；创建类命令（如新建文档）以 must-not-exist 为前置条件——目标已存在即拒绝，不可能覆盖既有内容。读后再写的命令（如 `view.addRow` 读视图笔记再建行）**同时要求两项能力**。反例：插件写文档时不带 `expectedHash`，覆盖了用户刚改的内容；或读后写只要求 `fs-write`。
- **UI 上下文命令仍宿主专属**；无 UI 上下文的公共命令对插件可用。反例：插件调用 `doc.openQuickly` 打开宿主浮层。
- **长任务对插件开放**：走 session 锁外分派 + 预算超时 + 取消令牌，受与宿主相同的终态口径约束（`CANCELLED` / `TIMED_OUT`、提交点前零副作用）。插件长任务与宿主共用 `RunRegistry`：`runId` 由宿主生成并出现在事件里，`command_cancel(runId)` 可取消；撤权 / 禁用 / 停用同时按插件取消其全部在途运行。反例：插件触发导出后在 session 锁内同步等待；或它的长任务不登记 `runId`，只能把插件整个停掉才能打断。
- **宿主管理面**是四条内部命令（`app.pluginList` / `app.pluginSetEnabled` / `app.pluginGrant` / `app.pluginRevoke`），**不进 ⌘K 命令面板**，入口是设置页；它们不是公共命令，插件不可调用。反例：把 `app.pluginGrant` 登记为公共命令，插件给自己授权。
- **插件命令不进 ⌘K 命令面板**：命令描述符的 `origin` 标明来源（`host` / `plugin`）；插件命令加载后动态并入命令清单（`command_list` 含它们、可按 ID 执行），但 manifest 只声明 ID、没有参数 schema，面板不展示。反例：把插件命令当成宿主命令排进面板，或反过来把它从 `command_list` 里藏掉。
- 插件命令与宿主命令在注册表里同名冲突时按 §1 拒绝加载。

## 6. UI：渲染器、插槽与事件

- 插件**不得新增语法**，只能注册围栏渲染器（按 info string 分派；未知 info string 一律退化为代码块）。反例：插件新增一种围栏语法并自行注册解析。
- 渲染器 ID 必须落在 `<pluginId>.` 之下；**与内建项走同一条准入路径**；不带前缀的贡献不进注册表；插件不得抢占内建 ID 或与其匹配集合相交。反例：插件注册 `iris` 或 `mermaid` 的同匹配渲染器。
- 渲染器的 `requires` 不得为空、必须 ⊆ manifest `permissions`（越界整插件拒绝），且必须含 `editor:decorate`。`editor:decorate` 只授予围栏渲染器调用，不得用于编辑器正文装饰。反例：渲染器声明空 `requires`，或 `requires` 里出现 `permissions` 未声明的能力。
- 渲染器调用是**异步沙箱调用**，返回**有界声明式树**；宿主**先校验后渲染**；校验失败不渲染并显式呈现错误态；**迟到结果丢弃**（文档已变更或渲染器已停用）。反例：把未经校验的树直接注入 DOM，或旧结果覆盖新内容。
- **声明式树的形状**（不另设版本字段，随 `apiVersion = 1`）：节点只有两种——`{kind:"text", value}` 与 `{kind:"element", tag, attrs?, children?}`；未知字段、未知 kind、未知 tag、类型不符一律拒绝（`RENDER_TREE_INVALID`，`details.path` 指向首个问题节点、`details.reason` 是短词）。**tag 白名单**（17 个）：`p` `span` `strong` `em` `code` `pre` `a` `ul` `ol` `li` `table` `thead` `tbody` `tr` `th` `td` `br`。**属性白名单**：`a.href`（scheme 仅 `http` / `https` / `mailto`；`javascript:` / `data:` / 相对路径一律拒）、`a.title`、`th` / `td` 的 `colspan` / `rowspan`（十进制整数 1–16）、`code.lang`（`[a-z0-9+#.-]{1,16}`）。`style` / `class` / `id` / `on*` / `data-*` / `src` 一律拒。**上限**：深度 ≤8、节点 ≤512、单文本 ≤8 KiB、整树 JSON ≤256 KiB、每节点属性 ≤4、单属性值 ≤256 B、每节点子节点 ≤64；超限即 `RENDER_TOO_LARGE`，**不截断**。反例：渲染器返回 `<style>`、`<img src="https://…">`、`onclick`，或一个 10 MiB 的文本节点。
- **渲染器调用面**（只读 IPC，不注册为命令）：`plugin_render({pluginId, rendererId, doc, info, source})` 成功返回校验后的树，失败是 IPC 错误。宿主→插件的方法名固定为 `render`，参数 `{rendererId, info, source, doc}`。每次调用**现场准入**：插件已启用、已准入、当前活跃，且 `rendererId` 属它声明的渲染器、该渲染器的 `requires` 全部已授权。超时 3 s；每插件并发 ≤2（超出 `RENDER_BUSY`）。错误码：`RENDER_TREE_INVALID`（`details.path` / `details.reason`）、`RENDER_TOO_LARGE`、`RENDER_TIMEOUT`、`RENDER_ERROR`（插件抛错或返回值非 JSON 对象）、`RENDER_BUSY`、`RENDER_UNAVAILABLE`（插件未激活 / 渲染器未注册）；准入拒绝仍用 `PLUGIN_ACCESS_DENIED` + §2 词表（`details.command` = `plugin_render`、`details.capabilities` = 缺的能力）。撤权 / 禁用 / 停用取消该插件在途的渲染调用。**渲染器围栏不进导出资源通道**（`export_assets_get` 只列 mermaid），导出按普通代码块（§2.7.2）。反例：把渲染器调用当 `command_execute` 执行，或未复核授权就复用缓存结果。
- 插件**不得注入任意 DOM / CSS**；样式只走「砚」的设计 token，由宿主注入容器（宿主按白名单 tag 自建节点、文本经文本节点写入，**不用 `innerHTML`**）。反例：渲染器返回带 `<style>` 或内联 `style` 的节点。
- **插槽只由宿主命名**（首个 = 状态栏项，`HOST_SLOTS`）；插件只贡献声明式描述，不决定布局。插槽贡献 `{contributionId, slot, label, icon?}`：`label` 1–40 字符、无控制字符；`icon` 取自宿主 token 白名单（`gear` / `info` / `warning` / `check` / `clock` / `link`），缺席即无图标。声明任何 `slots[]` 即要求 `permissions` 含 `ui:slot`（同 `networkAllow` ⊆ `network`）。反例：插件声明一个新插槽名并要求宿主开一个面板。
- **插槽调用面**：只读 IPC `plugin_slot_activate({pluginId, contributionId})` 现场准入（`ui:slot` 已授权、该贡献属该插件）后调插件 `invoke("slot.activate", {contributionId})`；超时 5 s，成功返回 null。同插槽多个贡献按 `pluginId` 再 `contributionId` 升序。点击不写 vault。错误码：准入拒绝用 `PLUGIN_ACCESS_DENIED`（`details.command` = `plugin_slot_activate`）；其余为 `SLOT_ACTIVATE_TIMEOUT` / `SLOT_ACTIVATE_ERROR` / `SLOT_UNAVAILABLE`（未激活或贡献未注册）。
- `editor:decorate` 能力只限围栏渲染器，不得用于编辑器正文装饰。
- **事件**按 manifest 订阅；载荷是**最小失效信号**（不携带完整数据、不保证顺序、不重放）；插件侧邮箱**有界**，洪泛时合并或丢弃；事件投递**不得阻塞内核**。投递语义：只投给 manifest 声明了该事件且实例活跃的插件；**按事件名合并**（每个已订阅事件名最多留一条「最新 + 合并计数」，邮箱上限 = 已订阅事件名数，故有界）；入队只做非阻塞更新，**不执行插件代码**；停用即清空，再激活不重放（只收之后的事件）。反例：插件订阅 `index.progress` 后把事件当数据流逐条落盘，或事件回调阻塞索引线程。
- **插件侧事件 API**：`iris.on(eventName, handler)`——`eventName` 必须是 manifest 已声明的订阅，否则抛错；`handler({name, payload, coalesced})` 同步执行，单次期限 1 s，抛错或超时只计数、不影响宿主与其他订阅；`payload` 与 commands.md 事件表同形（含 `runId` 的按原名）。不新增内核事件。反例：插件用 `iris.on` 订阅 manifest 未声明的事件，或回调里把事件当数据流做同步重活。

## 7. 运行时

- 宿主 API **全异步、带超时**；插件入口**不得阻塞内核与 UI 线程**。反例：插件同步调用占住 session 锁。
- **每插件一线程一运行时**（QuickJS，`rquickjs =0.15.0`，`loader` + `parallel` 特性，见 [ADR-0059](decisions.md)）；插件之间不共享运行时。
- 激活与停用是显式生命周期：停用**撤回全部贡献**（命令、渲染器、插槽、订阅）并**取消在途调用**；不得泄漏运行时与线程。反例：停用后线程仍在跑、渲染器仍能响应。
- 不做 Node 兼容、不做原生插件、不做热重载。反例：插件里 `require("fs")` 可用，或改 manifest 后自动重载。
- 插件侧全局 `iris` 对象：`iris.pluginId`、`iris.call(method, params)`、`iris.on(eventName, handler)`（§6 事件）。`render` / `slot.activate` 是宿主→插件 `invoke` 的方法名，不是 `iris.call` 的方法。

## 8. 安全模式与零插件

- 提供**安全模式**：启动标志、「下次以安全模式启动」、「立即卸载全部」三种入口；安全模式下**禁用全部插件**（不加载、不执行、不贡献）。反例：安全模式下仍加载已启用的插件。
- 安全模式是本次启动的运行时裁决，**不改写启用状态**：`iris.yaml` 的 `plugins.enabled` 原样保留，退出安全模式后仍按它生效。反例：安全模式把 `plugins.enabled` 改成空，用户退出安全模式后插件全没了。
- **零插件可完整运行**：宿主不依赖任何插件配置，`iris.yaml` 缺失或损坏时宿主照常打开 vault。反例：无 `iris.yaml` 的 vault 打不开，或类型化写入因插件配置缺失而失效。

## 9. 边界与门禁口径

- `iris-core` 保持零网络、零 JS 运行时；插件宿主是独立 crate `iris-plugin-host`，**`iris-core` 不得依赖它**；宿主（`src-tauri`）对它的依赖在运行时落地时引入。反例：内核 `Cargo.toml` 出现 `rquickjs` 或网络客户端。
- 网络客户端依赖只允许出现在 `iris-plugin-host` 的能力网关内；`xtask boundaries` 的 R5 manifest 扫描覆盖 `crates/*/Cargo.toml` 全部成员，**具名豁免口径由 [ADR-0059](decisions.md) 记录、豁免清单由 [ADR-0062](decisions.md) 随依赖落地**（只覆盖 `crates/iris-plugin-host/Cargo.toml`），`iris-core`、`src-tauri` 与外壳仍全检（含源码符号扫描）。
- 插件宿主不得引入 `.iris` 路径字面量（R9 白名单只覆盖内核三个写入面）。
- 插件条款不新增门禁规则；既有门禁的登记与范围修订（如 R4 / R9 白名单、R5 具名豁免）不算新增规则。

## 10. 分期落地（契约先行）

| 条款域 | 契约 | 实现 |
|---|---|---|
| §1 manifest 与原子准入、§2 启用与授权 | M6-8A（本文） | M6-8B |
| §3 能力网关（fs） | M6-8A | M6-8E |
| §3 能力网关（network / secure-storage） | M6-8A | M6-8F |
| §5 命令（插件命令、公共命令开放、写入 Actor、长任务） | M6-8A | M6-8D |
| §6 UI（渲染器 / 插槽 / 事件） | M6-8A | M6-8G |
| §7 运行时 | M6-8A | M6-8C |
| §8 安全模式与设置页 | M6-8A | M6-8H |

**激活接线与安全模式启动标志的已落地部分**（M6-8A–D 复核后续，v0.13.3）：开库成功且 session 锁释放后，按 `plugins.enabled` 与静态准入结论激活已启用且已准入的插件；`app.pluginSetEnabled(enabled=false)` 停用（撤回贡献、取消在途），`enabled=true` 重新激活；切库先停用旧库实例。激活失败只记日志、不阻塞开库。安全模式启动标志 `--safe-mode`（或环境变量 `IRIS_SAFE_MODE=1`）使本次启动跳过激活，不改写启用状态。

**设置页与安全模式其余入口已落地部分**（M6-8H，v0.13.3）：设置页「插件」页签是宿主管理面的入口（`app.pluginList` / `app.pluginSetEnabled` / `app.pluginGrant` / `app.pluginRevoke` 四条内部命令），呈现启停、声明 / 已授权 / 生效三列与未准入原因；安全模式补齐另两个入口——「下次以安全模式启动」是宿主 app data 里的标记文件（原子写、启动时**一次性消费**，读不到标记时按已挂起处理），「立即卸载全部」= 停用全部实例（取消在途）→ 本次会话进入安全模式（不再激活）→ 清空**该 vault** 的插件密钥（`purge_vault`）。两个入口都不改写 `iris.yaml` 的 `plugins.enabled`、都不动授权；密钥清理失败以 `purgeError` 显式回报，停用与安全模式不回滚。安全模式下 `plugin_admission` 返回**空快照**（不贡献：插件围栏退化为代码块、状态栏不出现插件项），管理面仍可用。入口是宿主 IPC（`plugin_safe_mode` / `plugin_safe_mode_apply`），不是第五条命令。

**文件网关已落地部分**（M6-8E，v0.13.3）：`fs.read` / `fs.list` / `fs.links` / `fs.backlinks` / `ext.get` / `ext.set` / `ext.remove` / `data.read|write|delete|list` / `cache.read|write|delete|list` 按上表方法面交付，每次调用现场准入与授权，`fs-read` / `fs-write` 分离，写入走原子写与条件校验；`plugins/` 不进 `file_list` 与 `fs.list`。

**网络与 secure-storage 网关已落地部分**（M6-8F，v0.13.3）：`net.fetch` 是 `iris.call` 的固定方法面（现场准入要求 `network`，manifest `networkAllow` 白名单由宿主 `NetContext` 传入）、`secrets.get|set|delete|list` 值只存 OS keychain 并按 vault + 插件隔离、宿主 app data 只存键名索引（不含值）；口径见 [architecture.md](architecture.md) §7.1 的 M6-8F 落地段。

**声明式 UI 与事件已落地部分**（M6-8G，v0.13.3）：围栏渲染器走 `plugin_render`（现场准入 + `requires` 全部授权 + `render` 3 s 超时 + 每插件并发 ≤2），返回值经 `iris-plugin-host` 的渲染树校验器与外壳 TS 校验器**双校验**后由宿主以白名单 tag / 属性自建 DOM；插槽贡献扩 `label` / `icon` 并走 `plugin_slot_activate`（状态栏项由宿主按 `pluginId` → `contributionId` 升序渲染）；事件投递改 `iris-plugin-host` 的按名合并邮箱 + `iris.on`，内核 sink 只入队不执行插件代码。

未落地前，任何文档都不得声称对应能力已交付。

## 11. 冻结清单（v0.14.0 · M6-11）

**自 v0.14.0 起，插件 API 面按 semver 兼容**（[spec.md](spec.md) §3.2、[ADR-0064](decisions.md)）；下列各项是全部冻结内容，未列者不承诺稳定，其余面仍按 0.x 惯例。

- **SDK 面**：宿主注入的全局 `iris` 对象只有三个成员——`pluginId`（string）、`call(method, params) -> Promise`、`on(eventName, handler)`；对象被 `Object.freeze`，不可改写。entry 模块可导出 `activate(iris)`（可返回 Promise） / `deactivate()` / `invoke(method, params)`。插件只允许目录内相对 import（`./`、`../`）；裸模块名 / `node:` / URL 一律拒绝。反例：插件 `import fs from "fs"`、改写 `iris.call` 或依赖未列的第四个 `iris` 成员。
- **插件可达的公共命令（8 条）**：`search.fullText`（`fs-read`）· `doc.save` / `doc.delete` / `doc.create` / `view.create`（`fs-write`）· `view.addRow`（`fs-read` + `fs-write`）· `export.docx` / `export.pdf`（`fs-read` + `fs-write`）。其余 **16 条**公共命令宿主专属（`command_not_exposed`；v0.15.0 新增的 `editor.normalizeParagraphs` 属宿主专属）。反例：插件调用 `doc.rename` 被放行。
- **事件（8 个）**：`index.progress` / `index.ready` / `index.error` / `doc.changed` / `links.changed` / `docs.changed` / `export.progress` / `export.done`。manifest 的 `events` 只能订阅这些；`iris.on` 的 `eventName` 必须在 manifest 已声明。反例：订阅 `foo.bar` 未报错。
- **方法面**：§3 表格列出的固定方法（`fs.read|list|links|backlinks`、`ext.get|set|remove`、`data.list|read|write|delete`、`cache.list|read|write|delete`、`net.fetch`、`secrets.get|set|delete|list`）；不进公共命令注册表、不承诺可扩展；未知方法 `INVALID_COMMAND`。反例：把新增的 `fs.stat` 当作已冻结方法。
- **权限清单 6 值**：`fs-read` / `fs-write` / `network` / `ui:slot` / `editor:decorate` / `secure-storage`。新增能力走 `apiVersion` 递增或新增权限名 + 版本演进。反例：在不递增 `apiVersion` 的前提下给既有权限扩义。
- **manifest 字段 9 个**（wire 名固定、大小写敏感）：`id` / `apiVersion` / `entry` / `permissions` / `networkAllow` / `commands` / `renderers` / `slots` / `events`。未知字段一律拒绝。反例：manifest 带 `version` 被加载。
- **渲染树形状**（§6）：只有 `{kind:"text", value}` 与 `{kind:"element", tag, attrs?, children?}` 两种节点；未知字段 / 未知 kind / 未知 tag / 类型不符一律拒绝。反例：依赖未登记的 `kind:"raw"`。
- **`apiVersion` 语义**：恒为 `1`，其他值整插件拒绝；`apiVersion` 指宿主 API 版本，不是插件版本。演进规则：新增能力 → 递增 `apiVersion` 或新增权限名并走版本演进；冻结后的破坏性 API 变更 → 大版本（[AGENTS.md](../AGENTS.md) 版本级别表）。
- **已知限制**：内核 `Session` 的公开方法仍是同步签名（[debt.md](debt.md) C46 余项）；插件不可见——插件侧 API 全异步。冻结范围不含宿主内部 API。

**取证**：每条都有现有测试兜底（`xtask gates --tier behavior` 运行）——`every_public_command_is_classified_for_plugins`（8 条 Allowed + 16 条 HostOnly 的分类与零能力拒绝）、`unknown_field_rejects_whole_plugin` / `api_version_must_be_one` / `unknown_permission_is_rejected`（manifest.rs）、`rejects_unknown_fields_and_kinds`（render_tree.rs）、`relative_import_within_plugin_is_allowed_and_escape_is_refused`（iris-plugin-host/tests/runtime.rs）、`plugin_capability_gate_is_checked_before_any_effect` 与 `zero_plugin_host_flow_remains_complete`（commands.rs）。按 [ADR-0064](decisions.md)，不新增常驻断言、不新增 doc-check / boundaries 规则。
