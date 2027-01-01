#--- {"why":"Columns count characters, and wide ones once."}
foo("日本語", {
  a: 1
})
foo("日本語", {
             a: 1
  })
é = {
"日本語" => 1,
      b: 2
}
日 = { a: 1,
b: 2
  }
#--- {"why":"The outermost call on the line that reaches the brace counts."}
foo(bar({
  a: 1
}))
foo(bar&.baz({
  a: 1
}))
foo(bar(1)&.baz({
  a: 1
}))
foo({
  a: 1
}.merge(1))
foo({
  a: 1
}&.merge(1))
foo([{
  a: 1
}])
foo(if a then {
  b: 1
} end)
foo(
  {
      a: 1
  })
#--- {"why":"A hash in a pair, with more pairs after it."}
foo(a: {
  b: 1
}, c: 2)
foo(a: {
  b: 1
},
    c: 2)
foo(a: 1, b: {
  c: 1
},
    d: 2)
x = { a: {
  b: 1
},
      "é": {
  c: 1
},
}
foo(a:
  {
  b: 1
},
  c: 1)
#--- {"others":{"Layout/ArgumentAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"}}}
foo({
      a: 1
    })
foo("é", {
  a: 1
})
#--- {"others":{"Layout/HashAlignment":{"Enabled":true,"EnforcedColonStyle":"separator","EnforcedHashRocketStyle":"separator"}}}
a = {
  "日本" => 1,
  b => 2
}
a = {
      b: 1,
  ccccc: 2
}
a = {
      b: 1, ccc:
  2,
  ccccc: 2
}
a = {
  b: 1,
  "a
  b": 2
}
a = {
  b: 1,
  **c
}
a = {
  b:,
  ccc: 1
}
#--- {"config":{"EnforcedStyle":"align_braces"}}
a << {
  a: 1
}
日本 = {
       a: 1
     }
#--- {"config":{"EnforcedStyle":"consistent"}}
foo({
      a: 1
    })
foo({
  a: 1
})
#--- {"others":{"Layout/HashAlignment":{"Enabled":true,"EnforcedColonStyle":"separator","EnforcedHashRocketStyle":"separator"}}}
a = {
  "日本" => 1,
  cccccccc => 2
}
#--- {"why":"The key is a block, which is on a single line if its braces are.","others":{"Layout/HashAlignment":{"Enabled":true,"EnforcedHashRocketStyle":"separator","EnforcedColonStyle":"separator"}}}
a = {
  foo(1,
      2) { 3 } => 1,
  bb => 2
}
a = {
  b => 2,
  foo(1,
      2) { 3 } => 1
}
a = {
  foo(1,
      2) { 3 } => 1,
  foooooooooooooooooooooooooooooooooooooo => 1
}
#---
not({
  a: 1
})
