#---
[1, 2].size
'a'.length
:a.count
{ a: 1 }.size
"a#{b}".size
[1, *a].size
{ a: 1, **b }.size
{ **b }.size
'a'.count('b')
'a'.count(b)
'a'.count("b#{c}")
[1].count(&:a)
[1].count { |a| a }
[1]&.size
A = [1].size
A = a([1].size)
a { [1].size }
a { b = [1].size }
a = 'b'.size
a { _1 + 'b'.size }
%w[a b].count
[].size
[[*a]].size
