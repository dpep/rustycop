#---
it 'a' do
  expect(a).to b
  expect { c }.to d
  is_expected.to e
  are_expected.to e
  x.expect(a)
end
it('b') { expect(expect(a)) }
it('c') { foo { expect(a) }; expect(a) }
it('c') { _1; expect(a); expect(a) }
it 'd' do
  aggregate_failures { expect(a); expect(a) }
  aggregate_failures('e') { expect(a); aggregate_failures { expect(a) } }
  aggregate_failures
end
it('f') { aggregate_failures { expect(a); expect(a) } }
it('f') { aggregate_failures { _1; expect(a) }; expect(a) }
it('g', :aggregate_failures) { expect(a); expect(a) }
it('g', aggregate_failures: true) { expect(a); expect(a) }
it('g', aggregate_failures: false) { expect(a); expect(a) }
it('g', { aggregate_failures: true }, 1) { expect(a); expect(a) }
it('g', aggregate_failures: false, 'aggregate_failures': true) { expect(a); expect(a) }
it('g', b: 1, **c) { expect(a); expect(a) }
it(expect(a)) { expect(b) }
describe 'h', :aggregate_failures do
  it('i') { expect(a); expect(a) }
  it('i', aggregate_failures: nil) { expect(a); expect(a) }
  context('j', aggregate_failures: false) { it('k') { expect(a); expect(a) } }
  it('l') { it('m') { expect(a); expect(a) } }
end
x&.foo(:aggregate_failures) { it('n') { expect(a); expect(a) } }
foo(:aggregate_failures) { _1; it('n') { expect(a); expect(a) } }
it('o') { it('p') { expect(a) }; expect(a) }
#--- {"config": {"Max": 2.9}}
it('a') { expect(a); expect(a); expect(a) }
it('a') { expect(a); expect(a) }
