#--- {"config": {"Max": 1}}
class A
  a = 1
  b = 2
end

class A
  a = 1
end

class A; end

class A
  # comment

  b = 2
  c = 3
end

class A
  a
  # last
end

class << self
  a = 1
  b = 2
end

class A
  class << self
    a
    b
  end
end

module M
  class << self
    a
    b
  end
end
#--- {"config": {"Max": 2}}
# The lines of classes and modules inside don't count, and one around nothing else has none.
class A
  a
  class B
    b
    c
    d
  end
  module C
    d
  end
  e
  f
end

class A
  class B
    a
    b
    c
  end
end

class A
  class B; end; a
  class C; end; class D
  end
  b
  c
  d
end

class A
  foo do
    class B
      class C
        a
      end
      b
    end
  end
  c
end
#--- {"config": {"Max": 1}}
# Assigned.
A = Class.new do
  a
  b
end
A = Struct.new(:a) do
  a
  b
end
A = ::Struct.new(:a) do
  a
  b
end
A = Foo::Struct.new(:a) do
  a
  b
end
A = Module.new do
  a
  b
end
A = Class.make do
  a
  b
end
A ||= Class.new do
  a
  b
end
A, B = Class.new do
  a
  b
end
A = foo do
  a
  b
end
A = Class.new
A = class B
  a
  b
  self
end
a = Class.new do
  a
  b
end
A = Class.new do
  _1
  b
end
#--- {"config": {"Max": 1, "CountComments": true}}
class A
  # a
  # b
end
#--- {"config": {"Max": 1, "CountAsOne": ["array"]}}
class A
  B = [
    1,
    2
  ]
end

class A
  class B
    C = [
      1,
      2
    ]
  end
  B = [
    1,
    2
  ]
  c
end
#--- {"config": {"Max": 1}}
# Other long values, and a singleton class that only counts when it is assigned.
A = [
  1,
  2
]
A = foo(
  1,
  2
)
class B
  A = class << self
    a
    b
    c
  end
end
#--- {"config": {"Max": 0}}
class A
  class B
    a
  end
end
#--- {"config": {"Max": 1}}
A = def b
  c
  d
end
A = module B
  c
  d
  self
end
