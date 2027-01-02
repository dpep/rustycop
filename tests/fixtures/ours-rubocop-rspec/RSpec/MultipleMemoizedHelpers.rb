#--- {"config": {"Max": 1}}
describe A do
  let(:a) { 1 }
  let('a') { 1 }
  let(a) { 1 }
  let(b) { 1 }
  let(:c, &c)
  let(:d) { let(:e) { 1 } }
  subject(:f) { 1 }
  foo { let(:g) { 1 } }
  foo { _1; let(:h) { 1 } }
  before { let(:i) { 1 } }
  it('j') { let(:j) { 1 } }
  context('k') { }
  context('l') { let(:l) { 1 } }
  context('l') { _1; let(:l) { 1 } }
  shared_examples('m') { let(:a) { 1 } }
  include_context('n') { let(:n) { 1 } }
end
foo do
  let(:a) { 1 }
  let(:b) { 1 }
  describe(B) { }
  bar { describe(C) { let(:c) { 1 } } }
end
describe(D) { let(:a) { 1 } }
describe(E) { let(:a) { 1 }; let(:"a") { 1 } }
#--- {"config": {"Max": 1, "AllowSubject": false}}
describe A do
  subject { 1 }
  subject!(:b) { 1 }
  subject(c) { 1 }
  let(:d) { subject(:e) { 1 } }
  subject(:f) { let(:g) { 1 } }
  subject(:h) { subject(:i) { 1 } }
  context('j') { subject { 1 } }
end
describe(B) { subject { 1 }; subject { 2 } }
describe(B) { subject { 1 }; let(a) { 2 } }
#--- {"config": {"Max": 0}}
describe(A) { let(:a) { 1 } }
describe(A) { }
