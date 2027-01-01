#---
# The first assignment that always runs decides, and where the offense is.
def a(foo)
  foo = 1
  foo
end

def b(foo)
  foo = 1 if bar
  foo = 2
  foo
end

def c(foo)
  foo ||= 1
  foo = 2
  foo
end

def d(foo)
  foo = foo.to_s
  foo = 2
  foo
end

def e(foo)
  foo += 1
  foo
end
#---
# Assignments that may not run.
def a(foo)
  bar { foo = 1 }
  foo
end

def b(foo)
  while bar
    foo = 1
  end
  foo
end

def c(foo)
  begin
    bar
  rescue
    foo = 1
  end
  foo
end

def d(foo)
  case bar
  when 1 then foo = 1
  end
  foo
end

def e(foo)
  bar { foo = 1 }
  foo = 2
  foo
end

def f(foo)
  bar && (foo = 1)
  foo
end
#---
# Read before, or never read at all.
def a(foo)
  bar(foo)
  foo = 1
  foo
end

def b(foo)
  foo = 1
end

def c(foo)
  foo, bar = 1, foo
  foo + bar
end

def d(foo)
  foo, bar = foo, 1
  foo + bar
end

def e(foo)
  foo, bar = 1, 2
  foo + bar
end

def f(foo)
  foo = 1
  foo = 2
  foo
end
#---
# Arguments of blocks, and those local to them.
bar do |foo|
  foo = 1
  foo
end

bar do |foo; baz|
  baz = 1
  foo + baz
end

bar { |foo| foo = foo + 1; foo }
#---
# Every kind of argument.
def a(b = 1, *c, d:, e: 2, **f, &g)
  b = c = d = e = f = g = 1
  [b, c, d, e, f, g]
end
#---
# Implicit references.
def a(foo)
  foo = 1
  super
end

def b(foo)
  foo = 1
  binding
end

def c(foo)
  super
  foo = 1
  foo
end
#--- {"config": {"IgnoreImplicitReferences": true}}
def a(foo)
  foo = 1
  super
end

def b(foo)
  foo = 1
  binding
end

def c(foo)
  super
  foo = 1
  foo
end
#---
# In a class or a method of its own.
def self.a(foo)
  foo = 1 unless foo
  foo = bar(foo) { |foo| foo }
  foo
end

def b(foo)
  foo = [1].map { |x| x + foo }
  foo = 2
  foo
end
#---
# In a loop, what reads the argument first reads what was assigned after that.
def a(foo)
  begin
    bar(foo)
    foo = 1
  end while baz
  foo
end

def b(foo)
  for x in baz
    bar(foo)
    foo = 1
  end
  foo
end

def c(foo)
  bar(foo)
  begin
    bar(foo)
    foo = 1
  end while baz
end
#---
# What is on the right of several targets runs before those that are calls.
def a(foo)
  foo.bar, baz = (foo = 1), 2
end

def b(foo)
  (foo = 1).bar, baz = (foo ||= 2), 3
  foo
end

def c(foo)
  foo.bar, baz = (foo ||= 2), 3
  foo = 1
  foo
end
