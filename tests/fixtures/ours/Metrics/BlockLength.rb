#--- {"config": {"Max": 1}}
foo do
  a
  b
end
foo { a }
foo do |x|
  a
  # b
end
foo do
  _1
  b
end
foo do
  it
  b
end
-> do
  a
  b
end
foo {}
Class.new do
  a
  b
end
Struct.new(:a) do
  a
  b
end
Foo.new do
  a
  b
end
foo { bar(<<~X) }
  a
  b
X
foo do
  foo do
    a
    b
  end
end
#--- {"config": {"Max": 1, "AllowedMethods": ["foo", "A.bar", "b.baz", "C.d.e"], "AllowedPatterns": ["^qu"]}}
foo do
  a
  b
end
x.foo do
  a
  b
end
A.bar do
  a
  b
end
B.bar do
  a
  b
end
bar do
  a
  b
end
b.baz do
  a
  b
end
b . baz do
  a
  b
end
C.d.e do
  a
  b
end
C.d do
  a
  b
end
qux do
  a
  b
end
aqu do
  a
  b
end
