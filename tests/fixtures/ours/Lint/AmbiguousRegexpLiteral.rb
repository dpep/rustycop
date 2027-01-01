#---
p /a/
p /a/, 1
p(/a/)
p /a/.b
p /a/.b.c
p /a/.b.c(1)
p /a/.b(1).c
p /a/ do |b| b end
p /a/ =~ b
p /a/ == b ? 1 : 2
p /a/ || b
p /a/, b: 1
p b: /a/
#---
a.p /a/
a.p /a/.b
a&.p /a/
a.p(1) { p /a/ }
a = p /a/
[p(/a/)]
p /a/ and b
p /a/.match(b) do |c| c end
expect /a/.b.c.d
a.b /a/.c, d: 1
a.b /a/ => 1
a.b /a/ => { c: 1 }
a.b /a/.c => 1
super /a/
#---
def a
  yield /a/
  return /a/
end
