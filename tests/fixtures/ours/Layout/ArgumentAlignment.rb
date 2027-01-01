#--- {"why":"Wide characters count twice, and a setter of an element is left alone."}
foo("日本語", 1,
    2)
日本語(1,
  2)
"日本語".foo(a: 1,
  b: 2)
a[1,
  2] = 3
a.[]=(1,
  2)
a[1,
    2]
a +
  b(1,
  2)
a.+(1,
  2)
foo(**a, b: 1,
  c: 2)
foo(**a,
  b: 1)
foo({ a: 1,
  b: 2 })
#--- {"why":"An argument that moves with the one it is in gets no fix of its own."}
foo(1,
  bar(2,
    3,
    baz(4,
        5)))
foo(1,
2,
  <<~A,
    a
  A
3)
#--- {"config":{"EnforcedStyle":"with_fixed_indentation"}}
foo(1,
    2)
foo.(1,
    2)
foo&.bar(1,
      a: 2,
      **b)
a[1,
    2] = 3
a[1,
    2]
	foo(1,
		2)
foo(a: 1,
    b: 2)
foo(**a,
    b: 2)
foo
  .bar(1,
       2)
#--- {"others":{"Layout/HashAlignment":{"Enabled":true,"EnforcedColonStyle":"separator"}}}
foo(1,
  2)
foo(a: 1,
  b: 2)
#--- {"config":{"EnforcedStyle":"with_fixed_indentation"},"others":{"Layout/HashAlignment":{"Enabled":true,"EnforcedHashRocketStyle":"separator"}}}
foo(1,
    2,
    a: 1,
    b: 2)
#--- {"config":{"IndentationWidth":4,"EnforcedStyle":"with_fixed_indentation"}}
foo(1,
  2)
