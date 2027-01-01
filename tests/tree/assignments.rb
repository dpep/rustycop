a = 1
@a = 1
@@a = 1
$a = 1
A = 1
A::B = 1
::A = 1
a::B = 1
a += 1
a ||= 1
a &&= 1
@a -= 1
@a ||= 1
@a &&= 1
@@a *= 1
@@a ||= 1
@@a &&= 1
$a **= 1
$a ||= 1
$a &&= 1
A <<= 1
A ||= 1
A &&= 1
A::B ||= 1
A::B &&= 1
A::B += 1
::A ||= 1
a, b = 1, 2
a, b = b, a
a, = list
*a = list
*, a = list
a, *b, c = list
a, (b, *c), d = list
(a, b) = list
(a, b), c = list
((a, b), c) = list
a.b, c[0], @d, @@e, $f, G, H::I, ::J = list
a = *b
a = 1, *b
a = b = c
a = [1, 2]
[a, @a, @@a, $a, A, ::A, A::B, a::B, $1, $&, $~, $stdout]
for a in b do 1 end
for a, b in c; 1; 2 end
for a in b
end
for @a in b do end
# shareable_constant_value: literal
SHARED = [1]
