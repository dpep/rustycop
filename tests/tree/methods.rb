private
class A
  attr_reader :a
  private
  public :a
  private def b; end
  private memoize def c; end
  private_class_method def self.d; end
  if a
    protected
  end
  private if b
  foo { module_function }
  foo(private)
  super
  yield
  x.private
end
B = Class.new(A) { private; attr_writer :b }
C = Struct.new(:a) do
  def d; end
end
::D = ::Struct.new(:a)
E = Data.define(:a)
Module.new { |m| private }
Foo::Class.new { private }
proc { 1 }
Proc.new { 1 }
Proc.new
::Proc.new { 1 }
proc(1) { }
a.lambda { }
lambda(&b)
def e
  raise "a" if b
  raise
  a or raise "b"
  a && return
  fail "x",
    1
  return [1]
  return (1)
  return 1, 2
  A::B::C
  a::B
  x.Foo()
  a.each_thing { |b = 1, *c, &d| }
  a = (b; c)
  a = begin b; c end
  foo([1, 2], { a: 1 }, 1..2, "#{a}")
  [1, 2]
  a = if b then c else d end
  while a do b end
  for a in b do c end
end
def call(a) = a
