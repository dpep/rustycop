#---
[1].count
{ a: 1 }.count
a.to_a.count
a.to_h.count
Array[1].count
Array[1, 2].count
Array(1).count
Hash(a).count
Hash[a].count
::Array[1].count
[1].count(1)
[1].count(&:a)
[1].count { |a| a }
[1].count { _1 }
b { [1].count }
b { |c| d; [1].count }
a.to_a(1).count
a.to_h { |b| b }.count
to_a.count
a&.to_a&.count
(1..3).to_a.count
a.to_a.count + 1
