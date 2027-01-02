#--- {"why": "metadata"}
describe A do
  it 'a', :skip, :b
  it 'a', :b, :pending
  it 'a', b: 1, skip: true
  it 'a', pending: true, skip: true
  it 'a', skip: false
  it 'a', skip: 'b'
  it 'a', 'skip' => true
  it 'a', :skip => true
  it 'a', **b, skip: true
  it(:skip) { }
  context :pending
  RSpec.it 'a', :skip
  foo.it 'a', :skip
  shared_examples 'a', :skip
end
#--- {"why": "where it is called"}
skip
RSpec.describe A do
  skip
  pending
  pending 'a'
  skip { a }
  skip('b') { a }
  pending { _1 }
  xit { a }
  xit 'b'
  xit
  xcontext('b') { }
  xdescribe { _1 }
  foo { skip }
  foo.skip
  it { skip }
  it { foo; pending }
  it { skip 'a' }
  it { skip { a } }
  it { foo { skip } }
  it { skip; _1 }
  before { skip }
end
context('only') { skip }
shared_examples('a') { pending }
xdescribe('b') { }
RSpec.xdescribe('b') { }
RSpec.xdescribe 'b'
RSpec.xit { }
foo; RSpec.xcontext { }
if a
  RSpec.xdescribe(B) { }
  xdescribe(B) { }
end
