#---
# Each kind of argument.
def a(b, c = 1, *d, e:, f: 2, **g, &h)
  1
end

def a(b, c = 1, *d, e:, f: 2, **g, &h)
  b
end

def a((b, c), _d)
  b
end

def a(b, &block)
  yield b
end

def a(&block)
  yield
end

def a(b,
      &block)
  b
end

def a(b  ,   &block)
  b
end

def self.a(b)
  1
end

a { |b| 1 }
#---
# What reads all.
def a(b) = super
def a(b) = binding
def a(b) = super()
def a(b)
  b = 1
end
#---
# Empty or not implemented.
def a(b); end

def a(b)
  raise NotImplementedError
end

def a(b)
  raise NotImplementedError, "no"
end

def a(b)
  raise ::NotImplementedError
end

def a(b)
  raise ArgumentError
end

def a(b)
  raise
end

def a(b)
  raise not_implemented
end

def a(b)
  fail "no"
end

def a(b)
  fail
end

def a(b)
  self.raise NotImplementedError
end

def a(b)
  raise NotImplementedError
  1
end

def a(b)
  raise NotImplementedError if c
end
#--- {"config": {"IgnoreEmptyMethods": false, "IgnoreNotImplementedMethods": false}}
def a(b); end

def a(b)
  raise NotImplementedError
end

def a(b)
  fail "no"
end
#--- {"config": {"AllowUnusedKeywordArguments": true}}
def a(b:, c: 1, d: 2, **e)
  d
end

def a(b, c:)
  1
end
#--- {"config": {"NotImplementedExceptions": ["A::B", "C"]}}
def a(b)
  raise A::B
end

def a(b)
  raise C
end

def a(b)
  raise NotImplementedError
end

def a(b)
  raise B
end
#---
def a(* others)
  1
end
