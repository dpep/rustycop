#---
a.b(&method(:c))
a.b(&c.method(:d))
a.b(1, &method(:c))
b(&method(:c))
a&.b(&method(:c))
a.b(&method('c'))
a.b(&method(d))
a.b(&c&.method(:d))
a.b(&method(:c).to_proc)
super(&method(:c))
a.b(&method(:c, 1))
a.b { |x| c(&method(:d)) }
