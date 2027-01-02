#--- {"source": "case a\nin b then 1\nin c then 2\nelse 3\nend\n"}
#--- {"source": "case a\nin b if c then 1\nin [d] then 2\nin (_) then 3\nin f then 4\nelse\nend\n"}
#--- {"source": "case a\nin Integer => b then 1\nin _ => c then 2\nin 3 then 4\nend\n"}
#--- {"source": "case a\nin _ | 1 then 2\nin 3\nelse\n  4\nend\n"}
#--- {"source": "case a\nin *b then 1\nin ^(c) then 2\nelse 3\nend\n"}
#--- {"source": "case a\nin 1\nin b\nend\n"}
