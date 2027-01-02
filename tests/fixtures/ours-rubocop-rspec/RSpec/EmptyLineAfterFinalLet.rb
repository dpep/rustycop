#---
describe A do
  let(:a) { 1 }
  let(:b, &c)
  foo
end
shared_context 'd' do
  let(:a) { 1 }
  let!(:b) { 2 }
  # rubocop:enable all
  let
  let(:c)
end
it_behaves_like 'e' do
  let(:a) { <<~B }
    text
  B
  foo
end
RSpec.include_context('f') { let(:a) { 1 }; foo }
context 'g' do
  let(:a,
      &b)
  let(:c, :d, &e)
  let(&f)
end
context 'h' do
  let(:a) { _1 }
  foo
  let(:b) { 1 }
end
context('i') { _1; let(:a) { 1 }; foo }
context 'j' do
  let(:a) do
    let(:b) { 1 }
    foo
  end
end
