#--- {"why":"Columns count characters, and wide ones once."}
foo("日本語", [
  1
])
foo("日本語", [
             1
  ])
é = [
"日本語",
      2
]
	x = [
	1
	]
#--- {"why":"The bracket is in a call, or in a pair."}
foo(bar&.baz([
  1
]))
foo([
  1
].first)
foo(a: [
  1
],
    b: 2)
foo(a: [
  1
], b: 2)
foo(*[
  1
])
foo([[
  1
]])
%w[
a
  ]
#--- {"others":{"Layout/ArrayAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"}}}
foo([
  1
])
foo([
  1,
  2
])
foo(a: [
  1,
  2
],
    b: 2)
a = [
    1,
    2
]
#--- {"others":{"Layout/ArgumentAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"}}}
foo([
      1
    ])
#--- {"config":{"EnforcedStyle":"align_brackets"}}
日本 = [
  1
]
日本 = [
       1
     ]
#--- {"config":{"EnforcedStyle":"consistent"}}
foo([
      1
    ])
#---
not([
  1
])
