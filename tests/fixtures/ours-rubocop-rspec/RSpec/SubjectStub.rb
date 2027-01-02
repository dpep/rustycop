#--- {"why": "which groups it starts from, and which nodes it enters"}
module A
  module B
    describe C do
      it { expect(subject).to receive(:a) }
      it { foo.bar { allow(subject).to receive(:a) } }
      it { [allow(subject).to(receive(:a))] }
      it { allow(subject).to receive(_1) }
      def self.a = expect(subject).not_to(have_received(:a))
      if a
        it { allow(subject).to receive(:b) }
      end
    end
  end
end
#--- {"why": "a module in a sequence is not entered"}
require 'a'
module A
  describe B do
    it { expect(subject).to receive(:a) }
  end
end
RSpec.shared_examples 'a' do
  subject(:b) { 1 }
  it { allow(b).to receive(:a) }
  it { is_expected.to have_received(:a) }
end
describe C do
  it { allow(subject).to receive_messages(a: 1).once }
  it { allow(subject).to foo { receive(:a) } }
  it { allow(subject).to eq(1) }
  it { allow(subject).foo receive(:a) }
  it { allow(subject, 1).to receive(:a) }
  it { allow(subject(1)).to receive(:a) }
end
#--- {"why": "names that inner groups define and hide"}
describe A do
  subject(:a) { 1 }
  subject! { 2 }
  let(:subject) { 3 }
  before { allow(a).to receive(:x) }
  it { allow(subject).to receive(:x) }
  it { allow(subject!).to receive(:x) }
  context 'b' do
    let(:a) { 4 }
    subject('c') { 5 }
    subject(:d, 1) { 5 }
    foo { subject(:e) { 6 } }
    it { allow(a).to receive(:x) }
    it { allow(d).to receive(:x) }
    it { allow(e).to receive(:x) }
    shared_examples 'f' do
      subject(:g) { 7 }
      it { allow(g).to receive(:x) }
    end
    it { allow(g).to receive(:x) }
  end
  it { allow(e).to receive(:x) }
end
