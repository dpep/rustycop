#---
expect(a).to receive(:b)
expect(a).to receive(:b).with(1).and_return(receive(:c))
expect(a).not_to have_received(:b)
expect(a).to_not receive
expect(a).to have_received(:b).with(receive(:c))
expect(a).to all(receive(:c), have_received(:b), receive(:d))
expect(a, b).to receive(:c)
expect { a }.to receive(:c)
expect(&a).to receive(:c)
expect(a)&.to receive(:c)
x.expect(a).to receive(:c)
expect(a).to x.receive(:c)
expect(receive(:a)).to b
expect(a).to(foo { receive(:c) })
allow(a).to receive(:c)
expect(a).to b(expect(c).to(receive(:d)))
expect(a).to b(have_received(:e), expect(c).to(receive(:d)))
foo.expect.to receive(:c)
expect(a.
  b).to receive :c
#--- {"config": {"EnforcedStyle": "receive"}}
expect(a).to receive(:b)
expect(a).to have_received(:b)
expect(a).to all(receive(:b), have_received(:b))
