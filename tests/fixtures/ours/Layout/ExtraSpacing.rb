#--- {"why":"The space that starts a percent array is no token of the parser's."}
a = %w[  a b]
b = %w[ a  b ]
c = %i[  a
       b]
d = %w[   ]
#--- {"why":"A token at the same column of a line nearby lines up with this one, unless all the lines in the group have the same token there."}
obj.  foo
a =   Foo
ab =  Bar
obj&.  foo  1
obj&.  foo  2
#---
alias   foo   bar
alias   baz   qux
alias   +     -
alias   :a    :b
undef   foo,  bar
undef   baz,  +
#---
def   self.foo(a)   1 end
def   self.bar?(a)  1 end
def   baz=(a)       1 end
def   +(a)          1 end
def   Foo.foo(a)    1 end
def   a.foo(a)      1 end
#---
p   ::Foo
p   ::Bar
x = ::Foo   +   1
x = ::Bar   -   1
y = A::B    *   1
y = A::c    &   1
z   [  ::A,   -1,  -a,  *a],  &b
z   [  ::B,   +1,  +a,  *b],  &c
#---
x   ?   1   :   2
y   ?   a   :   b
z.call   ?   @a  :   @@b
z.call   ?   $a  :   @@c
#---
f(  [1],   {a: 1},  ->(a) { a },  -> { b })
f(  [2],   {b: 1},  ->(b) { a },  -> { c })
a   [1]
b   [1]
c   (1)
d   (1)
def a
  yield   [1],  /a/
  yield   [2],  /b/i
  super   [1],  %r{a}
end
#---
f   'a',    "b",    :c,    :"d",    `e`,   ?f
f   'a',    "b#{1}",   :d,    :"e",    `f`,   ?g
f   'a\
b',         "c\
d",         :c
f   'a
b',         "c
d",         :c
#---
a  =  1 # one
ab  =  2 # two
  # three
abc  =  3   # four
=begin
=end
def a  # five
end    # six
x   # seven
y     # eight
#--- {"why":"Only an assignment lines up with `<<`, and by the end."}
a  << 1
ab = 2
a   + 1
ab -= 2
a  >> 1
abc == 2
a   << 1
abcd <= 2
#---
a = 1
b   = <<~X
  foo  bar
  bar  =  1
X
cde = 1
x   1
__END__
y   2
a   3
#---
{
  'a':   1,
  "b":  2,
  :c =>   3,
  d:   4, e:  5,
  "f" =>  6,
  1 =>    7
}
foo(
  a:   1,
  bc:  2,
  'd':    3
)
when_   1,
  2
#--- {"why":"`#` starts a comment, and a string or symbol whose text has it in front.","config":{"AllowBeforeTrailingComments":true,"AllowForAlignment":false}}
a   # b
a 1,   '#a'
a 1,   "#a"
a 1,   "\#a"
a 1,   "#{1}"
a 1,   '\#a'
a 1,   %q(#a)
a 1,   :'#a'
a 1,   "a#"
#--- {"why":"A heredoc's text is after its opening for the parser."}
a = [<<~A,   1,  2]
  b   c
A
f(<<~A)   # d
  #{1  +  2}   x
A
f <<~A   +   1
  x
A
f   <<~A,   <<~B
A
B
#--- {"why":"A type has the spacing of its column only where another column's varies. So both tokens after the equal signs are reported, or neither."}
a   =   -c
bb  =   -1

a   =   -1
bb  =   +1

a   =   1
bb  =   1.0

a   =   1r
bb  =   1

a   =   1i
bb  =   1e3

a   =   ::A
bb  =   A

a   =   ::A
bb  =   ::B

a   =   b
bb  =   b?

a   =   b?
bb  =   c!

a   =   @a
bb  =   @@a

a   =   $a
bb  =   @a

a   =   $1
bb  =   $a

a   =   $&
bb  =   $1

a   =   'a'
bb  =   "a"

a   =   'a'
bb  =   "a#{1}"

a   =   'a'
bb  =   %q(a)

a   =   "a"
bb  =   `a`

a   =   :a
bb  =   :"a"

a   =   :a
bb  =   :"a#{1}"

a   =   :a
bb  =   ?a

a   =   [1]
bb  =   (1)

a   =   {}
bb  =   -> {}

a   =   %w[a]
bb  =   %i[a]

a   =   %w[a]
bb  =   %W[a]

a   =   /a/
bb  =   %r{a}

a   =   !a
bb  =   -a

a   =   nil
bb  =   true

a   =   self
bb  =   nil

a   =   ..1
bb  =   ...1

a   =   (a)
bb  =   [a]

a   =   a::b
bb  =   b::c

a   =   __FILE__
bb  =   __LINE__

a   =   if a then b end
bb  =   while a do b end

a   =   -> { a }
bb  =   -> do a end

foo a   - b
bar     - b

foo a   * b
foo     *b

foo a   & b
foo     &b

a ? b   : c
a  ?b   : c

foo     { a }
a  =    { a: 1 }

foo     { a }
a  =->  { a }

foo     do a end
a  =->  do a end

foo     if a
a  =    if a then b end

foo     unless a
foo a   unless b

a = b   ? 1 : 2
a b     ? 1 : 2

(a  )
[a  ]

"#{a  }"
a { a  }

a = { a  => 1 }
b   = a  => 1

def a  (b) 1 end
fo  a  (b)

def a.+  (b) 1 end
fo  a.+  (b)

def a.b  (b) 1 end
fo  a.b  (b)

def a?  (b) 1 end
fo  a?  (b)

def   b? = 1
fo    b?

def a.  b? = 1
fo  a.  b?

x.a.  b?
y  .  b?
#--- {"why":"The same with a third token, right after another."}
a =  (1)
b =  (1)
fooab(1)

a =  (1)
b =  (1)
Fooab(1)

a =  (1)
b =  (1)
super(1)

a =  (1)
b =  (1)
a.bc.(1)

a =  (1)
b =  (1)
a.b&.(1)

a =  (1)
b =  (1)
a.b::(1)

a =  (1)
b =  (1)
a+b?(1)

a =  (1)
b =  (1)
a.b+(1)

a =  (1)
b =  (1)
x  ==(1)

a =  (1)
b =  (1)
x =->(a) {}

a =  ::A
b =  ::A
Fooab::A

a =  ::A
b =  ::A
abcde::A

a =  ::A
b =  ::A
@abcd::A

a =  ::A
b =  ::A
$abcd::A

a =  ::A
b =  ::A
12345::A

a =  ::A
b =  ::A
'abc'::A

a =  ::A
b =  ::A
:abcd::A

a =  ::A
b =  ::A
:"ab"::A

a =  ::A
b =  ::A
(abc)::A

a =  ::A
b =  ::A
[abc]::A

a =  ::A
b =  ::A
xy={}::A

a =  ::A
b =  ::A
ab=?a::A

a =  ::A
b =  ::A
x=nil::A

a =  ::A
b =  ::A
self ::A

a =  ::A
b =  ::A
foo a::A

a =  ::A
b =  ::A
foo! ::A

a =  ::A
b =  ::A
%w[a]::A

a =  ::A
b =  ::A
x =  ::A

a =  ::A
b =  ::A
/abc/::A

a =  ::A
b =  ::A
`abc`::A

a =  ::A
b =  ::A
x=<<A::A
A

a =  b?
b =  b?
abcd.b?

a =  b?
b =  b?
x ?  b? : 1

a =  -1
b =  -1
x    -1

a =  -1
b =  -1
x  = -1

a =  -1
b =  -1
a[b]=-1
#---
a  =   'b
  c'
bb =   'd
  e'

a  =   'b
  c'
bb =   "d
  e"

a  =   'b'
bb =   "d\
  e"

a  =   "d\\
  e"
bb =   "d\
  e"

a  =   'b\
  e'
bb =   "d\
  e"

a  =   "d\

  e"
bb =   "d\
  e"
#---
a  =   'b\
  c'
b  =   'e'
#--- {"why":"Comments only, and the lines after `__END__`, aren't lined up with."}
a =   1
# b   c

a  b
=begin
a  b
=end
a  =  b
bc =  b
__END__
a  =  b
#---
a  b
__END__
c  d
#--- {"source":"a  b\n__END__"}
#--- {"source":"a  b"}
#--- {"source":"a  b\nc  d"}
#---
x   = foo aa  do b end
xx  = xx(aa)  do b end

x   = foo aa  do b end
xx  = foo.aa  do b end

x   = xx(aa)  do b end
xx  = foo.aa  do b end

x   = ->(aa)  do b end
xx  = xx(aa)  do b end

x   = ->(aa)  { b }
xx  = xx(aa)  { b }

x   = (while a  do b end)
xx  = (until a  do b end)

x   = (while a  do b end)
xx  = (foo a,b  do b end)

x   = (for a in b  do c end)
xx  = (while a==b  do c end)

x   = foo a, b  { c }
xx  = foo(a, b)  { c }
#--- {"why":"The spaces in hashes aren't reported, but still tell the groups of lines."}
x = {
  bb:   2,
  a:    1,
  cfoo( 5,
   [    5]) => 3,

  d[    1] => 4
}
#---
a   =   ''
bb  =   'b'

a   =   ""
bb  =   ''

x   = a.+  (b)
xx  = a.b  (c)

x   = a.+  (b)
xx  = foo  (c)

x   = %w[a  b]
xx  = %w[c  d]

x   = %w[ a]  + 1
xx  = %w[aa]  - 1

x   = %w[ a]  + 1
xx  = %w[a ]  + 1

x   = %w[ a]  + 1
xx  = "aaaa"  + 1
#---
x   = a  if b
xx  = a  while b

x   = a  if b
xx  = a  unless b

x   = a  until b
xx  = a  rescue b

x   = %w[  a]
xx  = %w[  b]

x   = %w[  a]
xx  = foo(  a)

a   === 1
abcd == 2

a    != 1
ab   <= 1
abc  >= 1
foo   + 1
#---
result << "class:\
#{}"
result <<  a
result <<  "timestamp:1\n"
#--- {"why":"RuboCop looks for operators on the last line, where no token starts, and finds the one before"}
a   == a
=begin
=end
#---
z   [  ::A,   -1], b
z   [  ::B,   +1.0r]
#---
  # a
#---
abcde        = 1
\
# a
#---
%w[  \
a  b ]
