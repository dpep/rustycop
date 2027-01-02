#---
def a(&b)
  b.call
  b.call(1)
  b.call 1, *c
  b.call(d: 1)
  b.()
  b.(1)
  b[1]
  b&.call
end
def a(&b) = b.call
def self.a(c, &b) = b.call(c)
def a(&b)
  b.call { |c| c }
  b.call(1)
end
def a(&b)
  b.call(&c)
  b.call
end
def a(&b)
  b = c
  b.call
end
def a(&b)
  b ||= c
  b.call
end
def a(&)
  b.call
end
def a(&b)
  c { |b| b.call }
end
def a(&b)
  c { |d| b.call }
end
def a(&b)
  c { |d| b.call }
  e { |b| b.call }
end
def a(&b)
  def c = b.call
end
def a(&b); end
def a(&b) b.call(b.call) end
define_method(:a) { |&b| b.call }
