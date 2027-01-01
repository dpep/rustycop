#---
a { |b,;c| }
a { |b,| }
a { |b,c| }
foo(1,2,)
[1,]
[1,2 ,]
{a: 1,}
{a: 1,b: 2}
a,b = 1,2
a, = 1
(a,),b = 1
"#{[1,2]}"
foo(<<~A,1)
  b,c
A
foo(1,
  2)
foo(1,# a
  2)
%w[a,b]
?,
foo[1,2]
def a(b,c);end
#--- {"others":{"Layout/SpaceInsideHashLiteralBraces":{"Enabled":true,"EnforcedStyle":"no_space"}}}
{a: 1,}
{a: 1,b: 2,}
foo(1,)
#---
foo(<<~A,
  b
A
  1)
foo(<<~A,<<~B,2)
  b
A
  c
B
