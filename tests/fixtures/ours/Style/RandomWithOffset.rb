#--- {"source": "rand(6) + 1\n1 - rand(6)\nRandom.rand(6) - 1\n::Kernel.rand(1..6) + 2\n2 + Kernel::rand(1...6)\nrand(6).succ\nrand(-3..6).pred\nrand 6\nrand(6).next.succ\n"}
#--- {"source": "rand(6) + n\nn + rand(6)\nrand(n) + 1\nrand(1..n) + 1\nrand(1..) + 1\nrand(6) * 2\nrand + 1\nFoo.rand(6) + 1\n1 + 2\nrand(6)&.succ\nrand(1, 2) + 1\nrand(6).succ(1)\n"}
#--- {"source": "-3 + rand(0x10)\nrand(-5) + 1_000\nRandom.rand(6) +\n  1\n"}
