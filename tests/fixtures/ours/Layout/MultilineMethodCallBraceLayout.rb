#--- {"why":"Wide characters, commas and comments."}
日本(1,
  2
)
日本(
  1,
  2)
foo(
  "日本", )
foo("日本", # é
  2,
)
foo(1,
  2 # é
)
foo(1,
  2 # é
).bar
bar(foo(1,
  2 # é
))
foo(1, {
  a: 1
}
)
foo(
  1, [
    2
  ])
foo(1,
  2
  )
foo.(1,
  2
)
foo&.bar(
  1)
foo(1, bar(2,
  3
))
foo(1, bar(2,
  3)
)
a[1,
  2
]
foo(
)
#--- {"why":"Heredocs as the last argument."}
foo(1, <<~A
  é
A
)
foo(<<~A, 1
  é
A
)
foo(1, bar(<<~A)
  a
A
)
foo(1, a: <<~A
  a
A
)
foo(
  1, <<~A)
  a
A
#--- {"config":{"EnforcedStyle":"same_line"}}
日本(1,
  2
)
foo(1,
  2, # é
)
foo(1,
  2
).bar(3)
foo(bar(1,
  2
), 3)
foo(
  <<~A
    a
  A
)
#--- {"config":{"EnforcedStyle":"new_line"}}
日本(1,
  2)
foo(1,
  2)
foo(1,
  "日本",)
foo(1, [
  2
])
foo(1, <<~A)
  a
A
#--- {"others":{"Lint/HeredocMethodCallPosition":{"Enabled":true}}}
foo(1, <<~A
  a
A
)
foo(1, <<~A
  a
A
).bar
