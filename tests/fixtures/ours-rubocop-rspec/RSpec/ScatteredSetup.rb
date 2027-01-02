#---
describe A do
  before { a }
  before(:each) { b }
  before(:example) { c }
  after { a }
  before(:all) { d }
  before(:context) { e }
  before(:suite) { f }
  before(:suite) { }
  prepend_before { a }
  prepend_before { b }
  around { a }
  around { b }
  before(a) { b }
  before(a) { c }
  before('a') { b }
  before(:foo) { b }
  before(:foo) { c }
  before(:each, :foo) { d }
  before(foo: true) { e }
  before(:each, foo: true) { e }
  before(:bar, baz: 1) { f }
  before(:bar, baz: 1) { g }
  before(:bar, baz: 2) { g }
  before(baz: 1, bar: true) { h }
  before(:each, baz: 1, bar: true) { i }
  before(:each, { bar: true, baz: 1 }) { i }
  before(**x) { j }
  before { _1 }
  before(:all, :z) { _1 }
  x.before { a }
  def self.b; before { k }; end
  def self.c; before { k }; l; end
  def d; before { m }; end
  class << self; def e; before { n }; end; end
  class << self; def e; before { n }; end; o; end
  foo { before { p } }
  it('q') { before { q } }
  context('r') { before { r } }
  context 'r' do
    before { r }
    before { s }
  end
  include_context('t') { before { t }; before { t } }
  context('u') { _1; before { u }; before { u } }
end
#---
describe A do
  before { a }
  before { a }
  context 'b' do
    before { }
    before { b }
  end
  context 'c' do
    before { c }
    before { }
  end
  context 'd' do
    before do
      a
      b
    end

    let(:x) { 1 }

    before do
      c # comment
      d
      # last
    end
    after { 1 }
  end
  context 'e' do
    before { e }
    let!(:f) { 1 }
    before { g }
  end
  context 'e' do
    before { e }
    subject! { 1 }
    before { g }
  end
  context 'e' do
    before { e }
    include_context 'h'
    before { g }
  end
  context 'e' do
    before { e }
    include_examples('h') { 1 }
    before { g }
  end
  context 'e' do
    before { e }
    it_behaves_like 'h'
    let!(:f, &b)
    before { g }
  end
  context 'e' do
    before { e }
    it_behaves_like 'h'
    foo { let!(:f) { 1 } }
    before { g }
  end
end
#---
describe A do
  before do
    a <<~B
      b
    B
  end
  before do
    c(<<~D)
      d
    D
  end
end
describe A do
  before { a(<<~B) }
    b
  B
  before { c }
end
describe A do
  before { a }
  before { c(<<~B) }
    b
  B
end
describe A do
  before do
    <<~B
      b
    B
  end
  before { c }; d
end
