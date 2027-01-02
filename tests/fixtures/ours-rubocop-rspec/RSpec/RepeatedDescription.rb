#---
describe A do
  it('a') { 1 }
  specify('a') { 2 }
  it('a', :b) { 3 }
  it('a', b: true) { 4 }
  it { 5 }
  it { 5 }
  it("a") { 6 }
  foo { it('a') { 7 } }
  it('a') { _1 }
  it('a')
  context 'b' do
    it('a') { 8 }
  end
  include_examples('c') { it('a') { 9 } }
  it('d') { it('d') { 10 } }
  it(1) { 11 }
  it(1.0) { 12 }
  it('e', &f)
end
#---
describe A do
  its(:a) { 1 }
  its(:a) { 1 }
  its(:a) { 2 }
  its { 3 }
  its { 3 }
  it(:a) { 1 }
  it(:a, :b) { 1 }
  it(:a, :b) { 2 }
  it(:a, :c) { 3 }
  it(:b, :a) { 4 }
end
#--- {"why": "more than are compared one by one"}
describe A do
  it('a') { 1 }
  it('b') { 1 }
  it('c') { 1 }
  it('d') { 1 }
  it('e') { 1 }
  it('f') { 1 }
  it('g') { 1 }
  it('h') { 1 }
  it('a') { 2 }
  it('i', :a) { 1 }
  it('i', :b) { 1 }
  it('i', :a) { 2 }
end
