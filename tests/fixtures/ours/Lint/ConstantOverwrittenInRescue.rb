#--- {"source": "begin\n  a\nrescue => A\nend\nbegin\n  a\nrescue => A::B\nend\nbegin\n  a\nrescue => ::A\nend\nbegin\n  a\nrescue=>A\nend\n"}
#--- {"source": "begin\n  a\nrescue => A\n  b\nend\nbegin\n  a\nrescue B => A\nend\nbegin\n  a\nrescue => a\nend\nbegin\n  a\nrescue => a.b\nend\nbegin\n  a\nrescue =>\n  A\nend\nbegin\n  a\nrescue A\nrescue => B\nend\n"}
