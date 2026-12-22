### ChangeLog 0.28.0

##### Adicionado / Aprimorado:

- Reconstrução visual completa da interface em Slint alinhada ao `DESIGN.md` (nova paleta escura tática, `TopBar` de sistema com status real do CS2/hardware/perfil ativo, `Sidebar` responsiva expansível/compacta e hierarquia unificada em cartões e botões).
- Redimensionamento fluido da janela principal (`1100×700` mínimo, `1440×900` recomendado) e adaptação responsiva em todas as abas (`Painel`, `Otimizações`, `Configurar`, `Ranking CS`), `BindsView`, `CrosshairView`, `CrosshairWindow` e todos os modais.
- Nova suíte automatizada de verificação headless de layout, alinhamento, contenção, ausência de corte de texto, conformidade estrita de tokens de cor e dimensões em `pt_BR`, `en_US` e `ru_RU` (`ui/tests/layout_verification.rs`).

### ChangeLog 0.27.1

##### Corrigido:

- Corrigido erro na (Otimização de Energia da CPU no Windows), onde em alguns casos ao suspender, hibernar ou com baixo uso de CPU o Windows apresentada **BSOD** (*Blue Screen of Death*, ou **Tela Azul da Morte**)

- Corrigo erro ao compartilhar o projeto com amigos, agora o link do repositório ofícial é copiado para a área de transferência.
