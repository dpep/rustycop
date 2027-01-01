#--- {"why":"Wide characters, and operations of several kinds.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
日本 = a +
  b
日本 = "é" ||
"é"
日本 +
b
a and
b
a or
    b
if "日本" &&
  b
end
unless a ||
  b
end
while a +
    b
end
until a <
  b
end
for a in b +
  c
end
return a ||
  b
foo(a +
  b)
(a +
  b)
[a +
  b]
a = (b &&
c)
a.b = c +
d
a[1] = c +
    d
a[b +
c]
!a &&
b
a +
  b +
  c
a if b &&
c
a.+(
b)
a ? b :
  c +
d
if a ? b : c ||
d
end
private def a = b +
c
foo do
  a +
  b
end
return foo { a ||
b }
if foo { a ||
b }
end
if foo do _1 ||
b
end
end
a = -> { b ||
c }
a = b ? c ||
d : e
begin a +
b
end
return (a +
b)
return [a +
b]
foo a +
b
foo.bar = a ||
  b
	a = b +
	c
#--- {"config":{"EnforcedStyle":"indented"},"others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
if 日本 &&
   b
end
while a &&
  b
end
a if b &&
c
a = b +
    c
foo a +
    b
foo(a +
    b)
return a ||
       b
return a ||
  b
for a in b +
  c
end
case a +
  b
when c
end
if a && foo(b ||
  c)
end
if a[b ||
     c]
end
#--- {"config":{"EnforcedStyle":"indented","IndentationWidth":4},"others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
if a &&
  b
end
a = b +
  c
return a +
  b
#--- {"why":"Blocks without parameters of their own, and indices.","others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
foo a, bar { _1 +
  b }
foo a, bar { it +
       b }
foo a, bar { c +
  b }
a = foo { _1 +
  b }
a = foo { b +
  c }
a = begin
  b +
    c
end
x&.foo a +
  b
a[b +
  c] += d
#--- {"config":{"EnforcedStyle":"indented"},"others":{"Layout/IndentationWidth":{"Enabled":true,"Width":2}}}
x&.foo(a +
b)
a[b +
c] += d
a = [b +
c]
