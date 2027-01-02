#---
describe A do
  before { _1 }
  foo
  after(:each) { it }
  foo
  around { |a| a.call }
  before { a }
  after { b }
  before do
    a
  end
  after { b }
  foo.before { a }
  before(:each, &a)
  RSpec.before { a }
  append_before { a }
  # rubocop:enable Foo/Bar
  foo
  before { <<~B }
    a
  B
  after { a }
  let(:a) { before { a }; foo }
end
#--- {"config": {"AllowConsecutiveOneLiners": false}}
describe A do
  before { a }
  after { b }
end
