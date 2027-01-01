#---
a = {b: 1}
a = { b: 1}
a = {b: 1 }
a = { }
a = {}
a = {   }
a = {
}
a = {

  }
a = {  b: 1  }
a = {
  b: 1}
a = {b: 1
}
a = { # c
  b: 1}
a = {b: {c: 1}}
a = {"b" => '}'}
a = {"b": %w[a]}
a = {**b}
a = {b:}
f(**{a: 1})
case a
in {b: 1}
in {b: {c: 1 }}
in { }
in {}
in b: 1
end
f a: {b: "#{1}"}
"#{ {a: 1} }"
#--- {"config":{"EnforcedStyle":"compact","EnforcedStyleForEmptyBraces":"space"}}
a = { b: { c: 1 } }
a = { b: { c: { } } }
a = {}
a = {
}
a = { { a: 1 } => { b: 1 }}
a = {{ a: 1 } => 1 }
a = { b: -> {} }
a = { b: c { } }
a = { b: [] }
#--- {"config":{"EnforcedStyle":"no_space","EnforcedStyleForEmptyBraces":"no_space"}}
a = { b: { c: 1 } }
a = { b: 1 # c
}
a = { }
a = {
}
#---
a = {a: <<~A}
  b, c  ; {d}
  #{[1,2] ; {a: 1}}
A
a = { a: <<~A }
  b
A
a = {a: <<~A, b: 1, c: <<~B}
  b
A
  c
B
a = {a: 1, d: <<~A }
  b
A
a = {a: <<~A,
  b
A
  b: 2 }
a = { a: <<~A, # b
  b
A
  b: 2}
#---
{<<~A => 1 }
  b
A
{ <<~A => <<~B}
  b
A
  c
B
