#---
describe A do
  subject(:a) { 1 }
  subject! { 2 }
  subject!(:b) { 3 }
  foo { subject { 4 } }; bar
  context 'c' do
    subject { 5 }
  end
  it { subject { 6 } }
  include_context('d') { subject { 7 } }
  it_behaves_like 'd'
  subject
  foo.subject { 8 }
  subject { 9 }
end
describe(B) { subject { _1 }; subject { 1 } }
shared_examples 'e' do
  subject { 1 }
  subject { 2 }
end
