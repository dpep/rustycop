#--- {"why":"Wide characters in front of the dot.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
日本 = foo.bar
  .baz
日本 = foo.bar
         .baz
日本.foo
.bar
"日本".foo
    .bar
   .baz
日本 = foo
  .bar
foo(日本.bar
  .baz)
foo("日本", bar
.baz)
é = foo.bar.
  baz
	foo.bar
		.baz
foo
.(1)
foo.bar
  .(1)
#--- {"why":"In keywords, brackets and pairs.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
if 日本.foo
  .bar
end
while foo.bar
  .baz
end
return foo.bar
  .baz
a = [foo.bar
  .baz]
foo(a: bar.baz
  .qux)
foo(a: bar
  .qux, b: 1)
foo a: bar.baz
  .qux
foo(*bar.baz
  .qux)
foo(*bar
  .qux)
foo(**bar
  .qux)
foo(**bar.baz
  .qux)
{ "日本" => foo
  .bar }
{ a: foo.bar
  .baz }.qux
  .quux
{ a: 1 }.merge(b)
  .foo
foo({ a: bar
  .baz })
begin foo.bar
.baz
end
a ? foo.bar
  .baz : 1
a[foo.bar
  .baz]
a[1]
.b
a.b[1]
.c
a = b[1].c
  .d
A::B
.c
A::b.c
::D
a && b.c
  .d
#--- {"why":"After blocks.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
foo.bar { 1 }
  .baz
foo.bar { |日本|
  1
}
  .baz
foo.bar do
  1
end
  .baz
a = foo.bar { 1 }
  .baz { 2 }
  .qux
a = foo.bar do
  1
end.baz
  .qux
foo { 1 }
.bar
foo.bar { _1 }
  .baz
.qux
foo
  .bar { 1 }
    .baz
foo.map { it }.bar
  .baz
foo.bar(1) { 2 }&.baz
  &.qux
#--- {"why":"After a literal over several lines.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
foo([
  1
]
  .bar)
foo({
  a: 1
}
.bar)
(a
  b)
  .c
a = [1,
     2]
  .b
  .c
foo(
  1
).bar
  .baz
foo(
  1
)
  .bar
foo(1,
    2).bar
  .baz
foo(a: 1,
    b: 2)
  .c
a + b
.c
a = b + c.d
  .e
#--- {"config":{"EnforcedStyle":"indented"},"others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
日本.foo
    .bar
a = b.c
     .d
if a
  .b
end
return a
  .b
foo(a
  .b)
foo a.b
     .c
a = [b
  .c]
#--- {"config":{"EnforcedStyle":"indented_relative_to_receiver"},"others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
日本 = foo
  .bar
日本 = foo
      .bar
日本 = foo.bar
  .baz
日本 = "日本".bar
  .baz
foo { 1 }
.bar
foo
  .bar { 1 }
.baz
a = foo.bar do
  1
end
  .baz
foo(bar
  .baz)
a&.b = c
  .d
#--- {"config":{"EnforcedStyle":"indented","IndentationWidth":4},"others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
foo
  .bar
if foo
  .bar
end
#--- {"why":"Chains in pairs, and dots above.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
a
      .[](1)
x = a::
      b(1)
{ a: b ? c.d
  .e : 1 }
foo
  .bar(a: { b: 1 }.c
    .d)
foo.x
  .bar(a: b.c
    .d)
foo(a: b.c { 1 }
  .d)
foo(a: b.c {
  1
}
  .d)
foo(a: b.c {
  1
}.d
  .e)
foo a: b
     .c
  .d
{ a: b.c
      .d
    .e }
foo(a: { b: 1 }
  .c
  .d)
foo
  .bar { baz
  .qux }
foo
  .bar { baz
   .qux }
foo
  .bar { baz +
         x
  .qux }
foo
  .bar { x = baz.y
           .qux }
#--- {"why":"Colons, and dots above in a call without parentheses.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
x = foo(1) \
      ::bar(2)
foo
  .bar baz.x
  .qux
foo
  .bar baz.x
   .qux
foo
  .bar baz.x(1,
             2)
  .qux
foo
  .bar(1) ? (a.b
  .c) : a.b
  .c
