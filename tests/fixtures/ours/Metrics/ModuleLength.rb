#--- {"config": {"Max": 1}}
module A
  a
  b
end

module A
  a
end

module A
  module B
    a
    b
  end
end

module A
  class B
    a
    b
  end
  c
end
#--- {"config": {"Max": 1}}
A = Module.new do
  a
  b
end
A = ::Module.new do
  a
  b
end
A = Foo::Module.new do
  a
  b
end
A = Module.new(1) do
  a
  b
end
A = Module.make do
  a
  b
end
A = Class.new do
  a
  b
end
B::A = Module.new do
  a
  b
end
::A = Module.new do
  a
  b
end
A ||= Module.new do
  a
  b
end
A = Module.new do
  _1
  b
end
A = Module.new
