#---
describe A do
  A.new
  ::A
  B::A
  A::B
  x(A => A)
  A = 1
  context(A) { A }
  def a; A; end
  def self.a; A; end
  class << self; A; end
  class C < A; A; end
  module D; A; end
  Class.new { A }
  ::Class.new { A }
  Class.new(A)
  Struct.new(:a) { A }
  Data.define(:a) { A }
  b.class_eval { A }
  instance_exec { A }
  b&.class_eval { A }
  b.class_eval { _1; A }
  Class&.new { A }
  foo { A }
  described_class::A
  A::described_class
  A && A&.b
end
describe(A, B) { A; B }
describe(A) { |x| A }
describe(A) { _1; A }
describe('a') { A }
describe('a', A) { A }
context(A) { A }
x.describe(A) { A }
RSpec.describe(A::B) { A::B; ::A::B; B; C::A::B }
describe(::A::B) { A::B; ::A::B }
describe(A) { }
describe(A) { A }
describe A do
  describe B do
    A; B
    describe(A) { A; B }
    class C; describe(D) { D; B }; end
  end
  describe('c') { A }
end
#---
module A
  module B
    describe(C) { C; B::C; A::B::C; ::A::B::C; A::C; ::C }
    describe(B::C) { C; B::C; A::B::C }
    describe(A::B::C) { C; B::C; A::B::C; A }
    describe(::C) { C; ::C }
  end
  class B::D
    describe(E) { E; D::E; B::D::E; A::B::D::E; B::E }
  end
  class ::F
    describe(F) { F; A::F; F::F }
  end
  class foo::G
    describe(H) { H; G::H; foo::G::H }
  end
end
#---
describe(foo::A) { foo::A; A; ::A; bar::A; x = 1; x::A }
describe(self::A) { self::A; self::B; A; @a::A; (foo)::A; self::A::B }
describe(self::A::B) { self::A::B; A::B; @c::A::B; B }
#--- {"config": {"EnforcedStyle": "explicit"}}
describe A do
  described_class.new
  described_class::B
  x.described_class
  x&.described_class
  described_class(1)
  def a; described_class; end
  describe(::B::C) { described_class }
  A
end
describe(foo::A) { described_class }
describe('a') { described_class }
#--- {"config": {"SkipBlocks": true}}
describe A do
  foo { A }
  foo { _1; A }
  let(:a) { A }
  before { _1; A }
  it('a') { A; foo { A } }
  context('b') { A }
  RSpec.to { A }
  x.it { A }
  expect { A }.to raise_error { A }
  include_examples('c') { A }
  subject { A }
  not_to { A }
  foo(A) { B }
end
#--- {"config": {"OnlyStaticConstants": false}}
describe A do
  A::B
  A::A
  foo(A::B::C)
end
describe(A::B) { A::B::C; A }
#--- {"config": {"OnlyStaticConstants": false, "EnforcedStyle": "explicit"}}
describe(A) { described_class::B::C; foo(described_class::D) }
