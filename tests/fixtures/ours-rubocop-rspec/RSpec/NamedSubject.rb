#---
describe A do
  it { subject.a { subject } }
  it(subject) { subject(1) + subject() + b.subject + self&.subject }
  around { |a| subject { a } }
  foo { subject }
  it { _1 + subject }
  def a = subject
  RSpec.it { subject }
  let(:b) { subject }
end
#--- {"why": "a shared example around it, or in it"}
shared_examples 'a' do
  it { subject }
  context('b') { before { subject } }
end
shared_context 'a' do
  it { subject }
end
it 'c' do
  shared_examples('d') { subject }
  shared_examples('d') { it { subject } }
  subject
end
#--- {"config": {"EnforcedStyle": "named_only"}}
subject(:top) { 1 }
describe A do
  it { subject }
  context 'named' do
    subject(:a) { 1 }
    it { subject }
    context 'nearest' do
      subject { 2 }
      it { subject }
    end
    context 'only one child' do
      subject { 3 }
    end
    it { foo { subject } }
  end
  context 'first' do
    subject(:b) { 1 }
    subject { 2 }
    it { subject }
  end
  context('empty') { }
end
#--- {"config": {"IgnoreSharedExamples": false}}
shared_examples_for 'a' do
  it { subject }
end
