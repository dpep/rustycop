if a then b end
if a; b end
if a
  b
elsif c then d
elsif e
  f
else
  g
end
if a
end
if a
else
end
if a
  1
  2
else
  3
  4
end
unless a then b end
unless a
  b
else
  c
end
unless a; end
a if b
a unless b
(a; b) if c
() if a
a if b and c
a ? b : c
a ? b : (c ? d : e)
a ? () : ()
while a do b end
while a; b end
while a
end
until a
  b
  c
end
a while b
a until b
begin a end while b
begin a end until b
begin; a; rescue; b; end while c
(a) while b
if /a/ then 1 end
if (/a/) then 1 end
if /a#{b}/o then 1 end
if !/a/ then 1 end
if a..b then 1 end
if a...b then 1 end
if (a..b) then 1 end
if (a == 1)..(b == 2) && /c/ then 1 end
if a and (b..c) or /d/ then 1 end
while a..b do end
unless not a..b then end
/a/ ? 1 : 2
a && b || c
a and b or not c
case a when 1 then 2 end
case a
when 1, 2, *c then 3
when Integer; 4
when 5
  6
  7
when 8
else
  9
end
case
when a then b
else
end
case a
in 1 then 2
in Integer | Float => n
  n
in [] then 1
in [1, *, 2]
in [a, *b]
in a, b
in a, then 1
in *, a, * then 1
in [*, 1, *a]
in {} then 1
in {a: 1, b:, "c": 2, **rest}
in {a:, **nil}
in a: 1, b: Integer => c
in {"quoted":}
in Point(x:, y:)
in Point(1, *)
in Point[1]
in Point()
in Point[]
in Point[*, 1, *]
in A::B(a,)
in ^a
in ^@a
in ^(1 + 2)
in 1.. | ..1 | 1...2
in nil | true
in "a" | :b | /c/ | %w[a b]
in ->(x) { x > 1 }
in a if b
in a unless b
in [a, b] if c; d
in (1 | 2) => d
else
end
case a
in 1
  2
else
  3
end
a => {b:}
a => [b, c]
a in {b: Integer => c}
a in b
x = (a in 1)
1..2
1...2
(1..)
(..1)
(1...)
(a..b).each { }
a if a
a b if a b
a ? b : a
a if b
a || b ? b : c
