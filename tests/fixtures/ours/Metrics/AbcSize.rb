#--- {"config": {"Max": 0}}
# An `else` counts once more, an `elsif` is an `if` of its own.
def a
  if b then c end
end

def a
  if b then c else d end
end

def a
  if b then c elsif d then e end
end

def a
  if b then c elsif d then e else f end
end

def a
  b ? c : d
end

def a
  unless b then c else d end
end

def a
  case b when 1 then c else d end
end
#--- {"config": {"Max": 0}}
# Conditions.
def a
  while b do c end
end

def a
  until b do c end
end

def a
  begin; b; end while c
end

def a
  b rescue c
end

def a
  b && c || d
end

def a
  b == c
end

def a
  b != c
end

def a
  b <= c
end

def a
  b > c
end

def a
  b.map { |c| c }
end

def a
  b.foo { |c| c }
end

def a
  b.map(&:c)
end

def a
  b.foo(&:c)
end

def a
  case b
  in 1 then c
  in 2 then d
  end
end
#--- {"config": {"Max": 0}}
# Assignments.
def a
  b = 1
end

def a
  _b = 1
end

def a
  @b = 1
end

def a
  @@b = 1
end

def a
  $b = 1
end

def a
  b, c = 1, 2
end

def a
  b.c, d = 1, 2
end

def a
  b.c, d[1], (e.f, g) = 1, 2
end

def a
  b += 1
end

def a
  b.c ||= 1
end

def a
  b.c &&= d
end

def a
  b ||= c.d
end

def a
  b ||= yield
end

def a
  b ||= super
end

def a
  b.c = 1
end

def a
  b[1] = 1
end

def a
  for b in c do d end
end

def a
  b { |c, d = 1, *e, f:, g: 1, **h, &i| 1 }
end

def a
  b { |_c; d| 1 }
end

def a
  yield b
end
#--- {"config": {"Max": 0}}
# A second `a&.b` adds no condition, unless the variable changed.
def a(b)
  b&.c
  b&.d
end

def a(b)
  b&.c
  b = 1
  b&.d
end

def a(b)
  b&.c
  e = 1
  b&.d
end

def a(b, c)
  b&.d
  c&.d
end

def a
  b&.c
  b&.d
end

def a
  @b&.c
  @b&.d
end
#--- {"config": {"Max": 0, "CountRepeatedAttributes": false}}
# A repeated attribute counts once.
def a(b)
  b.c
  b.c
end

def a(b)
  b.c.d
  b.c.e
  b.c(1)
  b.c(1)
end

def a(b)
  b.c
  b = 1
  b.c
end

def a
  b
  self.b
  b.c
  self.b.c
end

def a
  self.b
  self.b = 1
  self.b
end

def a
  self.b
  self.b ||= 1
  self.b
end

def a
  B.c
  B.c
  A::B.c
  A::B.c
  ::B.c
end

def a
  @b.c
  @b.c
  @b = 1
  @b.c
  @@b.c
  @@b.c
  @@b = 1
  @@b.c
  $b.c
  $b.c
  $b = 1
  $b.c
end

def a
  b(1).c
  b(1).c
  b { c }.d
  b { c }.d
  [1].size
  [1].size
end

def a(b)
  b.c
  b.c = 1
  b.c
  b.d
  b.d
end

def a(b)
  b&.c
  b&.c
  b.c
end

define_method(:a) do
  C
  self.C
  C ||= 1
  self.C
end
#--- {"config": {"Max": 0}}
# What counts as a method, and what doesn't.
def self.a
  b
end

def a; end

def a(b, c = d); end

define_method(:a) { b }

define_method("a") { |b| b.c }

define_method(a) { b }

define_method(:a, 1) { b }

self.define_method(:a) { b }

foo.define_method(:a) { b }

define_method(:a) {}

define_method(:a) { _1.b }

define_method(:a) { it.b }
#--- {"config": {"Max": 0, "AllowedMethods": ["a"], "AllowedPatterns": ["^b"]}}
def a; d; end
def b; d; end
def bb; d; end
def c; d; end
define_method(:a) { d }
define_method(:b1) { d }
define_method(:c) { d }
#--- {"config": {"Max": 2}}
# Exactly as much as allowed.
def a; b; c; end
def a; b; c; d; end
#--- {"why": "Ruby leaves a zero in some numbers, and not in this one.", "config": {"Max": 191.95}, "source": "def a\n  b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;\n  b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;\n  b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;\n  b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;b;\nend\n"}
