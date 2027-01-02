#---
describe A do
  it('a') { b }
  it { b }
  it('c') { b }
  it('d', :e) { b }
  it('f', :e) { b }; it('g', :e) { b }
  it('h', e: 1) { b }
  specify('i') { b }
  it('j') { }
  it('k') { }
  it { }
  it('l')
  its(:a) { b }
  its(:c) { b }
  its(:a) { b }
  its(:a, :e) { b }
  it('m') { |x| b }
  it('n') { _1 }
  context('o') { it('p') { b } }
  foo { it('q') { b } }
end
describe(B) { _1; it('a') { b }; it('c') { b } }
shared_examples('d') { it('a') { b }; it('c') { b } }
#--- {"why": "more than are compared one by one"}
describe A do
  it('a') { 1 }
  it('b') { 2 }
  it('c') { 3 }
  it('d') { 4 }
  it('e') { 5 }
  it('f') { 6 }
  it('g') { 7 }
  it('h', :x) { 1 }
  it('i') { 1 }
  it { 1 }
  it { 1 }
end
