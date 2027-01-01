#---
a {b}
a { b}
a {b }
a {}
a { }
a {
}
a {|x| b }
a { |x| b}
a {|x|
  b }
a { |x|
  b}
a {
  b}
a {b
}
a {;b }
a { # c
  b}
-> {b}
->(x) {b}
->(x) { }
a {_1}
a {it }
a {  b  }
a {  |x|  b  }
lambda {|x| }
a { || b }
a {"#{b}"}
#--- {"config":{"EnforcedStyle":"no_space","EnforcedStyleForEmptyBraces":"space","SpaceBeforeBlockParameters":false}}
a { b }
a {}
a { }
a {
}
a { |x| b }
a {|x| b}
a { |x|
  b }
-> { b }
->(x) {}
a { b
}
#---
a {<<~A}
  b
A
a { <<~A}
  b
A
a {<<~A }
  b
A
a {|x|<<~A }
  b
A
a { foo <<~A, 1}
  b
A
a { <<~A
  b
A
}
