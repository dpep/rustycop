#---
describe A do
  let(:a) { 1 }
  let('a') { 2 }
  let!(:a) { 3 }
  subject(:a) { 4 }
  subject { 5 }
  subject!(:subject) { 6 }
  let(a) { 7 }
  let(:"a#{b}") { 7 }
  let(:a) { _1 }
  let(:a, &b)
  x.let(:a) { 8 }
  context('b') { let(:a) { 9 } }
end
describe(B) { let(:a) { 1 } }
describe(C) { _1; let(:a) { 1 }; let(:a) { 1 } }
shared_examples('d') { let(:a) { 1 }; let(:a) { 1 } }
RSpec.describe(D) { let(:é) { 1 }; let('é') { 1 } }
