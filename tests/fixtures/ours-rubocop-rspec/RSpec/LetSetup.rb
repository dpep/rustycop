#---
describe A do
  let!(:a) { 1 }
  let!('b') { 1 }
  let!(:c, &d)
  let!(:e) { 1 }
  let!(:f) { 1 }
  let!(:g) { g }
  let!("h#{i}") { 1 }
  let!(:j, 1) { 1 }
  let!(:k) { _1 }
  let!(:l)
  foo.let!(:m) { 1 }
  foo { let!(:n) { 1 } }
  it { let!(:o) { 1 } }
  let(:p) { let!(:q) { 1 } }
  before { let!(:r) { e } }
  it { f(1); self.f; f = 1; f }
  context 'inner' do
    let!(:a) { 2 }
    let!(:b) { 2 }
    let!('b') { 2 }
    let!(:s) { 2 }
  end
  it_behaves_like 't' do
    let!(:u) { 1 }
    let!(:s) { 1 }
  end
  context('v') { _1; let!(:w) { 1 } }
end
let!(:x) { 1 }
shared_context('y') { let!(:z) { 1 } }
foo.describe { let!(:z) { 1 } }
