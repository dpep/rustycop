#--- {"why": "what is around it"}
foo
module A
  describe B do
    subject { 1 }
    foo
  end
end
describe B do
  subject { 1 }
  foo
  subject! { _1 }
  foo
  foo { subject(:a) { 1 }; foo }
  subject(:b, &c)
  foo
end
RSpec.shared_examples 'c' do
  def a
    subject { 1 }
    foo
  end
end
subject { 1 }
foo
#--- {"why": "the group is all there is"}
describe B do
  subject { 1 }
  foo
end
