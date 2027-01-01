#--- {"why":"Wide characters, comments and heredocs."}
日本.
  foo
日本&.
  foo
foo.
  (1)
foo. # é
  bar
foo.

  bar
foo::
  bar
foo(<<~A).
  é
A
  bar
foo(1, <<~A, b: <<~B).
  a
A
  b
B
  bar
<<~A.
  a
A
  bar
<<~A&.foo(<<~B).
  a
A
  b
B
  bar
foo
  .
  bar
foo
  &.
  bar
foo {
  <<~A
    a
  A
}.
  bar
foo(
  1).
  bar
foo.bar.
  baz.
  qux
foo.
  bar = 1
#--- {"config":{"EnforcedStyle":"trailing"}}
日本
  .foo
日本
  &.foo
foo
  .(1)
foo # é
  .bar
foo
  # é
  .bar
foo(<<~A)
  é
A
  .bar
<<~A
  a
A
  .bar
foo&.bar(<<~A)
  é
A
  .baz
foo
  .
  bar
foo
  .bar
  .baz { 1 }
  .qux
	foo
		.bar
#--- {"why":"Both styles, for a todo file."}
foo.
  bar
foo
  .bar
