---
type: view
name: 文献库
layout: table
folder: 文献
row_type: source
---

# 文献库

```iris
where: type = "source" and rating >= 4
sort: rating desc, title asc
columns: [title, rating]
```

评分 ≥4 的文献。视图笔记导出时 `iris` 块退化为代码块（spec §2.8），说明文字照常。
