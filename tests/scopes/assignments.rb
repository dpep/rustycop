def operators
  a ||= 1
  a += a = 2
  a &&= 3
  b = b
  c = 1
  c = c + 1
  c = 2
  d ||= d
  foo.e ||= (f = 1)
  f -= 1
end

def multiple
  a, b = 1, 2
  a, b = b, a
  c, (d, *e), *f, foo.g, @h = foo
  (i, *j), k = foo
  *l = foo
  m = n = 1
  o, = foo
  [c, e, m]
end

def captured
  a = 1
  a = 2
  foo { a }
  a = 3
  a = 4
  b = 1
  foo { b = 2 }
  c = 1
  foo { bar { c += 1 } }
  c = 2
end
