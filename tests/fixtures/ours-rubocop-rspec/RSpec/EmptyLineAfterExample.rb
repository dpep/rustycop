#---
describe A do
  it { a }
  it { _1 }
  foo
  specify('a') { b }
  it 'c' do
    d
  end
  it { e }
  it('f')
  pending { a }; foo
  it { a } # why
  # rubocop:enable Foo/Bar
  # why
  foo
  its(:a) { <<~B }
    b
  B
  it { a }
  RSpec.it { a }
  foo
  it { a }
end
if a
  it { b }
  foo
end
#--- {"config": {"AllowConsecutiveOneLiners": false}}
describe A do
  it { a }
  it { b }
end
