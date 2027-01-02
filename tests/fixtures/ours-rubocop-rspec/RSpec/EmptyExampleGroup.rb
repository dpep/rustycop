#---
describe(A) { }
describe(A) { _1 }
describe A do
  context('b') { let(:c) { 1 } }
  context 'd' do
    foo { it 'e' }
  end
  context('f') { before { it } }
  context('g') { foo.before { it } }
  context('h') { RSpec.it 'i' }
  context('j') { RSpec.it('k') { } }
  context('l') { it_behaves_like 'm' }
  context('n') { super { it } }
  context('o') { -> { it } }
end
#--- {"why": "branches"}
context 'a' do
  if b
  elsif c
    it
  end
end
context 'a' do
  b ? 1 : include_examples('c')
end
context 'a' do
  case b
  when 1 then nil
  else
    foo
    it
  end
end
context 'a' do
  foo
  x = [(it if b)]
end
context 'a' do
  foo x: (it if b)
end
context 'a' do
  while b
    it
  end
end
context 'a' do
  case b
  in 1 then it
  end
end
context 'a' do
  begin
    it
  end
end
context 'a' do
  if b
    foo
    it if c
  end
end
#--- {"why": "where it says nothing"}
def a
  context('b') { }
end
it 'c' do
  context('d') { }
  foo { context('e') { } }
end
it { _1; context('f') { } }
#--- {"why": "what a correction takes along"}
describe A do
  foo; context('b') { }; bar
  x = context('c') do
    # why
  end
  RSpec.context('d') {
  } # note
end
