#---
a = foo(<<~A)
  b, c  ; {d}
  #{[1,2] ; {a: 1}}
A
a = foo( <<~A )
  b
A
a = foo(<<~A, 1, <<~B)
  b
A
  c
B
a = foo(1, <<~A )
  b
A
a = foo(<<~A,
  b
A
  2 )
a = foo( <<~A, # b
  b
A
  2)
#--- {"config":{"EnforcedStyle":"space"}}
a = foo(<<~A)
  b, c  ; {d}
  #{[1,2] ; {a: 1}}
A
a = foo( <<~A )
  b
A
a = foo(<<~A, 1, <<~B)
  b
A
  c
B
a = foo(1, <<~A )
  b
A
a = foo(<<~A,
  b
A
  2 )
a = foo( <<~A, # b
  b
A
  2)
#--- {"config":{"EnforcedStyle":"compact"}}
a = foo(b(<<~A))
  b, c  ; {d}
  #{[1,2] ; {a: 1}}
A
a = foo(b( <<~A ))
  b
A
a = foo(b(<<~A, 1, <<~B))
  b
A
  c
B
a = foo(b(1, <<~A ))
  b
A
a = foo(b(<<~A,
  b
A
  2 ))
a = foo(b( <<~A, # b
  b
A
  2))
#--- {"config":{"EnforcedStyle":"compact"}}
f ()
#--- {"config":{"EnforcedStyle":"space"}}
f ()
f ( )
#--- {"config":{"EnforcedStyle":"compact"}}
a( "b\
c")
