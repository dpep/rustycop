foo(a = 1) { a }
a = 2
foo { a = b = 3 }
foo do |a, (b, *c), d = a, *e, f:, g: 1, **h, &i; j|
  j = [a, b]
  foo { |j| a }
end
class K < (l = Foo)
  a = 1
  foo { a = 2 }
end
class << (m = self)
  m
end
module N
  a
end
def (o = foo).p(a, b = a, *, **nil)
  o
end
def q(a, ...) = bar(...)
->(a) { b }
lambda { |_, _| a }
foo { _1 + _2 }
it = 1
foo { it }
bar.foo(r = 1) { it }
foo { |x| it = x }
[l, m, r]
BEGIN { s = 1 }
END { s }
foo { |t| foo { |u| t = u }; t }
