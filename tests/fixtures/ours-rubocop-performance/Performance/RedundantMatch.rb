#---
a if b.match(/c/)
a unless /c/.match(b)
a if b.match('c')
a if 'b'.match(c)
a if b.match(c)
b.match(/c/)
a = b.match(/c/)
a while b.match(/c/)
begin; a; end until b.match(/c/)
case a.match(/b/) when nil then 1 end
a.match(/b/) ? 1 : 2
a if b.match(/c/) && d
a.match(/b/) { |c| c }
a if a.match(/b/, 1)
a if b&.match(/c/)
a if /b/.match(c ? 1 : 2)
a if /b/.match(c || d)
a if /b/.match(c..d)
a if /b/.match(c d)
a if /b/.match(c(d))
a if /b/.match(c + d)
a if /b/.match(c == d)
a if /b/.match(c.d)
a if /b/.match(c, d)
def c = (a if /b/.match(yield 1))
def c = (a if /b/.match(yield(1)))
a if /b/.match(c[1])
a if /b/.match(!c)
def a
  b.match(/c/)
end
def a
  b.match(/c/)
  nil
end
a { b.match(/c/) }
a { b.match(/c/); 1 }
if a
  b.match(/c/)
else
  d
end
