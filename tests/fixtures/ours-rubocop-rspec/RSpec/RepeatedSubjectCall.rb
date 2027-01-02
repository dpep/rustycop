#---
describe A do
  subject { 1 }
  subject(:a) { 1 }
  subject!(:b, :c) { 1 }
  it { expect { subject }.to b; expect { subject }.not_to b }
  it { subject; expect { subject }.not_to b }
  it { expect { a }.to c; expect { a }.to c; expect { b }.to c; expect { b }.to c }
  it { expect { a; subject }.to c }
  it { expect { a; a; a }.to c }
  it { subject; expect { subject.b }.to c }
  it { subject; expect { foo(subject) }.to c }
  it { subject; expect { foo&.b(subject) }.to c }
  it { subject; expect { subject&.b(subject) }.to c }
  it { subject; expect { foo { subject } }.to c }
  it { subject; expect { subject(1) }.to c }
  it { subject; expect { _1; subject }.to c }
  it { subject; x.expect { subject }.to c }
  it { subject; expect(subject) }
  it { subject; expect(foo { subject }) }
  it { expect { [subject, subject] }.to c }
  it { }
  it { _1; subject; expect { subject }.to c }
  context 'd' do
    subject(:d) { 1 }
    it { a; expect { a }.to c; d; expect { d }.to c }
  end
  it { d; expect { d }.to c }
  if foo
    it { subject; expect { subject }.to c }
  end
  foo { it { subject; expect { subject }.to c } }
  def foo; it { subject; expect { subject }.to c }; end
  foo(it { subject; expect { subject }.to c })
end
shared_examples 'e' do
  subject(:f) { 1 }
  it { f; expect { f }.to c; subject; expect { subject }.to c }
  context('g') { subject(:h) { 1 }; it { h; expect { h }.to c } }
end
foo { describe(B) { it { subject; expect { subject }.to c } } }
module C
  describe(B) { it { subject; expect { subject }.to c } }
end
describe(B) { subject { 1 }; subject { 1 } }
