#--- {"why":"Wide characters, in keys that align by width."}
a = { "日本" => 1,
  b => 2 }
日本 = { a: 1,
  b: 2,
  "é":   3,
  c:4 }
foo(a: 1,
  **b,
  c: 2)
foo(**a,
  b: 2)
foo(a => 1, b: 2,
  c: 3)
a = { a:, b:,
  c:,
   d: 1 }
a = { a: 1,
      b:
  2,
      c:   3 }
#--- {"why":"The same pair twice."}
a = { b: 1,
  c: 2, c: 2,
  c: 2 }
#--- {"config":{"EnforcedHashRocketStyle":"table","EnforcedColonStyle":"table"}}
a = {
  "日本" => 1,
  "é" => 2,
  c    =>   3
}
a = {
  "日本": 1,
  é: 2,
  ccccc:   3,
  d:,
  **e,
  f:
    1
}
a = { a: 1, b: 2,
  cc: 3 }
a = {
  "a" => 1,
  b: 2,
  ccccc: 3
}
a = {
  "a
  b" => 1,
  c => 2
}
a = {
  a => 1,
  "b
  ccccccc" => 2
}
#--- {"config":{"EnforcedHashRocketStyle":"separator","EnforcedColonStyle":"separator"}}
a = {
  "日本" => 1,
  b => 2,
      c   =>   3
}
a = {
  日本: 1,
  b: 2,
  cccccccccc: 3,
  d:,
  **e
}
foo a: 1,
  bbbbb: 2
a = {
  a => 1, b => 2,
  ccc => 3
}
a = {
  a => 1,
  "b
  c" => 3
}
a = {
  a: 1,
  b => 3,
  ccc: 1
}
#--- {"config":{"EnforcedHashRocketStyle":["key","table"],"EnforcedColonStyle":["separator","key"]}}
a = {
  a => 1,
  bbb => 2,
  cc   => 3
}
a = {
  a    => 1,
  bbb  => 2,
  cc   => 3
}
a = {
    a: 1,
  bbb: 2,
  cc: 3
}
#--- {"config":{"EnforcedLastArgumentHashStyle":"ignore_implicit"}}
foo(a: 1,
  b: 2)
foo({ a: 1,
  b: 2 })
yield a: 1,
  b: 2
super(a: 1,
  b: 2)
#--- {"config":{"EnforcedLastArgumentHashStyle":"ignore_explicit"}}
foo(a: 1,
  b: 2)
foo({ a: 1,
  b: 2 })
yield({ a: 1,
  b: 2 })
super({ a: 1,
  b: 2 })
#--- {"config":{"EnforcedLastArgumentHashStyle":"always_ignore"}}
foo(1, { a: 1,
  b: 2 })
foo({ a: 1,
  b: 2 }, 1)
foo&.bar(a: 1,
  b: 2)
#--- {"others":{"Layout/ArgumentAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"}}}
foo(a: 1,
  b: 2)
foo(1, a: 1,
  b: 2)
foo(
  a: 1,
    b: 2)
foo(1,
  a: 1,
    b: 2)
yield a: 1,
  b: 2
foo(1, {
  a: 1,
    b: 2 })
#--- {"why":"The last of equal pairs decides."}
a = { b: 1,
  c: 2,
    c: 2 }
#--- {"others":{"Layout/ArgumentAlignment":{"Enabled":true,"EnforcedStyle":"with_fixed_indentation"}}}
foo(
  **a, b: 1,
    c: 2)
foo(**a,
  b: 1,
    c: 2)
foo
  .bar(a: 1,
    b: 2)
foo(
  1).bar(a: 1,
    b: 2)
#--- {"config":{"EnforcedHashRocketStyle":"table","EnforcedColonStyle":"table"}}
a = { **a, b: 1,
      ccc: 2 }
a = { b: [
  1], c: 1,
      ddd: 2 }
#--- {"why":"Styles that a hash can't have, tried because another one fits.","config":{"EnforcedHashRocketStyle":["separator","key","table"],"EnforcedColonStyle":["table","separator","key"]}}
a = { b => 1, cc => 2,
      ddd   => 3 }
a = { b => 1,
  ccc: 2,
      dd   =>   3 }
a = { b => 1, cc   =>   2 }
a = { "b
  c" => 1,
   d => 2 }
#--- {"config":{"EnforcedHashRocketStyle":"table","EnforcedColonStyle":"separator"}}
a = { b => 1, c => [
  2],
      ddd => 3 }
a = { b: 1,
      ccc: 2, d: 3 }
#--- {"why":"The key is a block, which is on a single line if its braces are.","config":{"EnforcedHashRocketStyle":"table"}}
a = {
  foo(1,
      2) { 3 } => 1,
  bb => 2
}
#--- {"config":{"EnforcedHashRocketStyle":"separator"}}
a = {
  foo(1,
      2) { 3 } => 1,
  bb => 2
}
a = {
  foo {
    1
  } => 1,
  bb => 2
}
a = {
  bb => 2,
  foo(1,
      2) { 3 } => 1
}
#--- {"config":{"EnforcedHashRocketStyle":"table"}}
a = {
  bb => 2,
    foo(1,
      2) { 3 } => 1
}
