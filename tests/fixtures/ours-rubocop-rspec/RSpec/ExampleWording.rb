#--- {"why": "how each is corrected"}
describe A do
  it('should') { }
  it('Should') { }
  it('should  have   spaces ') { }
  it('should try it') { }
  it('should play') { }
  it('should y') { }
  it('should go') { }
  it('should fix') { }
  it('should SHOUT') { }
  it('should TRY it') { }
  it('should BE it') { }
  it('should Have it') { }
  it('should 1') { }
  it('should be-have') { }
  it('should, a') { }
  it('should-a b') { }
  it('shoulder a') { }
  it('should not a') { }
  it('SHOULD NOT a') { }
  it('Should Not be a') { }
  it('should not be') { }
  it('should not been') { }
  it("shouldn't be a") { }
  it("SHOULDN'T be a") { }
  it("SHOULDN'T BE a") { }
  it('shouldn’t a') { }
  it('should n’t a') { }
  it('will a') { }
  it('Will') { }
  it('will not a') { }
  it('WON’T a') { }
  it("won't be a") { }
  it('it a') { }
  it('It  a') { }
  it('it') { }
  it('it should a') { }
  it('ſhould a') { }
  it('should é') { }
  it('should É') { }
  it('should aſ') { }
end
#--- {"why": "how it is written"}
describe A do
  it("should #{a} b") { }
  it("should a #{b}") { }
  it("#{a} should") { }
  it("should\ta\\b") { }
  it("\x73hould a") { }
  it("should \"a\"") { }
  it(%(should a)) { }
  it(%q[will a]) { }
  it('should a' ' b') { }
  it('should ' "#{a} b") { }
  it('should a ' \
     'b') { }
  it("should a
    b") { }
  it(<<~B) { }
    should a
  B
  it(<<~B) { }
    it #{a}
    b
  B
  it(?s) { }
  it(:should) { }
  it('should a', :b) { _1 }
  it('should a')
  foo.it('should a') { }
  foo&.it('should a') { }
  specify('should a') { }
  it('should a', :b) { }
  it('') { }
  it { }
end
#--- {"config": {"CustomTransform": {"have": "has", "not": "NOT"}, "IgnoredWords": ["Only", "really"]}}
describe A do
  it('should only really have') { }
  it('should ONLY') { }
  it('should HAVE') { }
  it('should be') { }
end
#--- {"config": {"DisallowedExamples": ["Works", " does  IT ", "a #{b}"]}}
describe A do
  it('works') { }
  it(' WORKS ') { }
  it('does   it') { }
  it("does\tit") { }
  it("a #{b}") { }
  it('wor' 'ks') { }
  it(<<~B) { }
    works
  B
  it('works it') { }
  it('should works') { }
end
#--- {"config": {"DisallowedExamples": []}}
it('works') { }
