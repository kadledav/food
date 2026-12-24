// Made by tools/basic-foods/build.py, do not change by hand. Values of 100 g from
// USDA FoodData Central (public domain, CC0); docs/zakladni-potraviny.md.
// name|other names|usual grams|kcal|protein|carbs|fat|upper fat if higher|fiber|saturated fat|sugars|salt|flags, - for none of them|o for an estimate
export const LIST = `Rohlík|bílý rohlík, pečivo|43|272|10.8|49.7|2.4||2.2|0.5|4.6|1.51|-|
Rohlík tukový|tukový rohlík, rohlík máslový|43|293|9.9|50.4|4.3||2.3|0.6|1.8|1.36|-|
Kaiserka|houska, žemle, bulka, pečivo|55|293|9.9|50.4|4.3||2.3|0.6|1.8|1.36|-|
Bageta světlá|bageta, francouzská bageta, francouzský chléb, veka|100|272|10.8|49.7|2.4||2.2|0.5|4.6|1.51|-|
Toustový chléb světlý|toust, toastový chléb, bílý chléb|50|266|8.8|46.7|3.3||2.7|0.7|5.7|1.23|-|
Toust opečený světlý|topinka na sucho, opečený toastový chléb|44|290|9|51.6|4||2.9|0.8|6.2|1.34|-|
Chléb celozrnný pšeničný|celozrnný chléb, celozrnný toust, grahamový chléb|60|252|12.4|36.7|3.5||6|0.7|4.3|1.14|-|
Chléb vícezrnný|vícezrnný chléb, chléb se semínky, cereální chléb|60|265|13.4|35.9|4.2||7.4|0.9|6.4|0.95|-|
Dalamánek celozrnný|dalamánek, celozrnný rohlík, celozrnná houska, grahamový rohlík, celozrnné pečivo|70|266|8.7|43.6|4.7||7.5|0.8|8.5|1.3|-|
Žitná bulka|žitný rohlík, žitné pečivo|60|286|10.3|48.2|3.4||4.9|0.6|1.2|1.62|-|
Hamburgerová houska|bulka na hamburger, houska na hot dog|55|279|9.8|48.3|3.9||1.8|0.8|7.3|1.24|-|
Croissant máslový|croissant, kroasan, loupák|60|406|8.2|43.2|21||2.6|11.7|11.3|0.96|c|
Pita chléb|pita, arabský chléb|60|275|9.1|53.5|1.2||2.2|0.2|1.3|1.34|-|
Pita celozrnná|celozrnný pita chléb|60|262|9.8|49.8|1.7||6.1|0.2|2.9|1.05|-|
Tortilla pšeničná|tortilla, wrap, placka|62|299|7.9|47.7|7.4||2.6|3.4|3.7|1.83|-|
Tortilla kukuřičná|kukuřičná placka|30|215|4.3|39.7|2.3||4.5|0.4|4|0.09|-|
Bagel|bejgl|95|275|10.5|51.1|1.6||2.3|0.2||1.33|-|
Focaccia|italská placka|80|249|8.8|34|7.9||1.8|0.9|1.8|1.4|-|
Knäckebrot žitný|knäckebrot, křehký chléb, křupavý chléb|20|366|7.9|65.7|1.3||16.5|0.1|1.1|1.02|-|
Suchar pšeničný|suchary, dietní suchar|20|390|12.1|70.3|3.2||6.3|0.4|0.9|1.5|-|
Grissini|tyčinky z těsta, italské tyčinky|20|412|12|65.4|9.5||3|1.4|1.3|1.78|-|
Strouhanka||15|395|13.3|67.5|5.3||4.5|1.2|6.2|1.83|-|
Krutony|osmažené kostky chleba, opečený chléb do polévky|15|407|11.9|68.4|6.6||5.1|1.5||1.75||
Mléko plnotučné (3,3 %)|plnotučné mléko, čerstvé mléko, tučné mléko|250|61|3.1|4.8|3.2||0|1.9|4.8|0.11|-|
Mléko nízkotučné (1 %)|nízkotučné mléko|250|42|3.4|5|1||0|0.6|5|0.11|-|
Mléko polotučné (2 %)|mléko 2 %|250|50|3.3|4.8|2||0|1.3|4.8|0.12|-|
Mléko odtučněné|odstředěné mléko, mléko 0 %|250|35|3.4|4.9|0.2||0|0.1|4.9|0.1|-|
Kozí mléko|mléko kozí|250|69|3.6|4.5|4.1||0|2.7|4.5|0.12|-|
Podmáslí (1 %)|podmáslí, kysané podmáslí|250|40|3.3|4.8|1.1||0|0.7||0.37|-|
Kysané mléko plnotučné|kyška, acidofilní mléko, zákys|250|62|3.2|4.9|3.3||0|1.9|4.9|0.26|-|
Kefír nízkotučný (1 %)|kefír, kefírové mléko|250|43|3.8|4.8|1||0|0.7|4.6|0.1|-|
Jogurt bílý (3,3 %)|jogurt, bílý jogurt, jogurt bílý|150|61|3.5|4.7|3.2||0|2.1|4.7|0.12|-|
Jogurt bílý nízkotučný (1,6 %)|nízkotučný jogurt, light jogurt|150|63|5.2|7|1.6||0|1|7|0.18|-|
Jogurt bílý odtučněný|jogurt 0 %|150|56|5.7|7.7|0.2||0|0.1|7.7|0.19|-|
Jogurt řecký 0 %|řecký jogurt odtučněný, skyr|140|61|10.3|3.6|0.4||0|0.1|3.3|0.09|-|
Jogurt řecký 2 %|řecký jogurt nízkotučný|140|73|9.9|3.9|1.9||0|1.2|3.6|0.09|-|
Jogurt řecký 5 %|řecký jogurt|140|97|9|4|5||0|2.4|4|0.09|-|
Jogurt ovocný nízkotučný|ovocný jogurt light|150|99|4|18.6|1.1||0|0.7|18.6|0.13|-|
Smetana na vaření 12 %|smetana na vaření, smetana do kávy|50|131|3.1|4.3|11.5||0|7|4.1|0.15|c|
Smetana 20 %|smetana na vaření tučná|50|195|3|3.7|19.1||0|10.2|3.7|0.18|c|
Smetana ke šlehání 31 %|smetana, šlehačka, smetana ke šlehání|50|292|2.2|3|30.9||0|19.3|3|0.09|c|
Smetana ke šlehání 36 %|tučná smetana|50|340|2.8|2.8|36.1||0|23|2.8|0.07|c|
Šlehačka ve spreji|šlehačka slazená|20|257|3.2|12.5|22.2||0|13.8|8|0.02|c|
Zakysaná smetana 12 %|kysaná smetana, zakysaná smetana light|50|135|2.9|4.3|12||0|7.5|0.2|0.22|c|
Zakysaná smetana 19 %|zakysaná smetana tučná|50|198|2.4|4.6|19.4||0|10.1|3.4|0.08|c|
Kondenzované mléko slazené|salko, zahuštěné mléko|30|321|7.9|54.4|8.7||0|5.5|54.4|0.32|-|
Kondenzované mléko neslazené|tatra, mléko do kávy, zahuštěné mléko neslazené|20|134|6.8|10|7.6||0|4.6||0.27|-|
Sušené mléko plnotučné|mléko v prášku|20|496|26.3|38.4|26.7||0|16.7|38.4|0.93|-|
Sušené mléko odtučněné|odtučněné mléko v prášku|20|362|36.2|52|0.8||0|0.5|52|1.34|-|
Syrovátka|sladká syrovátka|250|27|0.8|5.1|0.4||0|0.2|5.1|0.14|-|
Eidam 45 % (tučný)|eidam, eidamský sýr, sýr, tvrdý sýr, plátkový sýr, edam|40|357|25|1.4|28.6||0|18.7|0|2.43|c|
Gouda|sýr gouda, tvrdý sýr|40|356|24.9|2.2|27.4||0|17.6|2.2|2.05|c|
Ementál|ementálský sýr, tvrdý sýr|40|393|27|1.4|31||0|18.2|0|0.47|c|
Čedar|cheddar, sýr čedar|30|408|23.3|2.4|34||0|19.2|0.3|1.64|c|
Mozzarella|mozarela, sýr mozzarella|60|299|22.2|2.4|22.1||0|13.9|0|1.22|c|
Mozzarella light|mozzarella částečně odtučněná|60|254|24.3|2.8|15.9||0|10.1|1.1|1.55|c|
Hermelín (camembert)|hermelín, camembert, plísňový sýr|60|300|19.8|0.5|24.3||0|15.3|0.5|2.1|c|
Brie|sýr brie, plísňový sýr|50|334|20.8|0.5|27.7||0|17.4|0.5|1.57|c|
Niva (modrý sýr)|niva, modrý sýr, plísňový sýr, roquefort, gorgonzola|40|353|21.4|2.3|28.7||0|18.7|0.5|2.87|c|
Cottage sýr|cottage, cottage cheese, zrnitý sýr|150|98|11.1|3.4|4.3||0|1.7|2.7|0.79|-|
Cottage sýr light (1 %)|cottage nízkotučný|150|72|12.4|2.7|1||0|0.6|2.7|1.02|-|
Tvaroh měkký odtučněný|tvaroh odtučněný, nízkotučný tvaroh, tvaroh bez tuku|125|72|10.3|6.7|0.3||0|0.2|1.9|0.93|-|
Parmazán|parmezán, grana padano, strouhaný sýr|15|392|35.8|3.2|25||0|14.8|0.1|2.94|c|
Feta|balkánský sýr, sýr feta, sýr do salátu|50|265|14.2|3.9|21.5||0|13.3|0|2.85|c|
Smetanový sýr krémový|cream cheese, pomazánkový sýr, krémový sýr|30|350|6.2|5.5|34.4||0|20.2|3.8|0.79|c|
Smetanový sýr light|cream cheese light|30|208|7.8|6.7|16.7||0|10|3.3|0.79|c|
Ricotta|sýr ricotta|60|150|7.5|7.3|10.2||0|6.4|0.3|0.28||
Ricotta light|ricotta částečně odtučněná|60|138|11.4|5.1|7.9||0|4.9|0.3|0.25||
Kozí sýr čerstvý|kozí sýr, měkký kozí sýr|40|264|18.5|0|21.1||0|14.6|0|1.15|c|
Kozí sýr tvrdý|zrající kozí sýr|30|452|30.5|2.2|35.6||0|24.6|2.2|1.06|c|
Gruyère|gruyere, švýcarský sýr|30|413|29.8|0.4|32.3||0|18.9|0.4|1.79|c|
Vejce vařené|vejce, vajec, vejce slepičí, vajíčko, vajíčka, vejce natvrdo, vařené vejce, vejce naměkko|50|155|12.6|1.1|10.6||0|3.3|1.1|0.31|-|
Vejce syrové|syrové vejce, vajíčko syrové|50|143|12.6|0.7|9.5||0|3.1|0.4|0.35|-|
Vejce sázené|volské oko, smažené vejce, sázená vejce|50|196|13.6|0.8|14.8||0|4.3|0.4|0.52||
Míchaná vejce|míchaná vajíčka, smaženice z vajec, vaječina|120|149|10|1.6|11||0|3.3|1.4|0.36||
Omeleta|vaječná omeleta|120|154|10.6|0.6|11.7||0|3.3|0.3|0.39||
Vejce ztracené|zastřené vejce, pošírované vejce|50|143|12.5|0.7|9.5||0|3.1|0.4|0.74|-|
Vaječný bílek|bílek, bílky|33|52|10.9|0.7|0.2||0|0|0.7|0.42|-|
Vaječný žloutek|žloutek, žloutky|17|322|15.9|3.6|26.5||0|9.6|0.6|0.12|-|
Křepelčí vejce|křepelčí vajíčko|9|158|13.1|0.4|11.1||0|3.6|0.4|0.35|-|
Kachní vejce|kachní vajíčko|70|185|12.8|1.4|13.8||0|3.7|0.9|0.36|-|
Máslo|čerstvé máslo|10|717|0.8|0.1|81.1||0|50.5|0.1|0.03|c|
Máslo přepuštěné (ghí)|přepuštěné máslo, ghí, ghee|10|900|0|0|100||0|60|0|0|c|
Olej slunečnicový|olej, slunečnicový olej, rostlinný olej|10|884|0|0|100||0|10.3|0|0|-|
Olej řepkový|řepkový olej|10|884|0|0|100||0|7.4|0|0|-|
Olej olivový|olivový olej|10|884|0|0|100||0|13.8|0|0.01|-|
Olej kokosový|kokosový olej, kokosový tuk|10|892|0|0|99.1||0|82.5|0|0|-|
Olej lněný|lněný olej|10|884|0.1|0|100||0|9|0|0|-|
Olej sezamový|sezamový olej|5|884|0|0|100||0|14.2|0|0|-|
Olej sójový|sójový olej|10|884|0|0|100||0|15.7|0|0|-|
Olej arašídový|arašídový olej|10|884|0|0|100||0|16.9|0|0|-|
Olej z vlašských ořechů|ořechový olej|10|884|0|0|100||0|9.1|0|0|-|
Margarín 80 % tuku|margarín, tuk na pečení, rostlinný tuk|10|717|0.2|0.7|80.7||0|15.2|0|1.88|-|
Margarín roztíratelný 60 % tuku|rama, flora, roztíratelný tuk|10|533|0.2|0.9|59.8||0|12.1|0|1.54|-|
Margarín roztíratelný 45 % tuku|margarín light|10|401|0.3|0|44.5||0|11.1|0|1.79|-|
Sádlo vepřové|sádlo, škvařené sádlo|10|902|0|0|100||0|39.2|0|0||
Sádlo husí|husí sádlo|10|900|0|0|99.8||0|27.7|0|0||
Majonéza|majolka|15|680|1|0.6|74.8||0|11.7|0.6|1.59||
Majonéza light|nízkotučná majonéza, majonéza odlehčená|15|238|0.4|9.2|22.2||0|3.4|3.6|2.07||
Dresink caesar|caesar dresink, césar|25|542|2.2|2.8|57.9||0.5|8.8|2.8|3.02||
Dresink tisíc ostrovů|thousand island|25|379|1.1|13.8|35.1||0.8|5.1||2.41||
Dresink francouzský|francouzská zálivka|25|419|0.9|16.4|39.1||2.4|6.1||1.65||
Zálivka s olejem a octem|vinaigrette, zálivka, zálivka na salát|15|449|0|2.5|50.1||0|9.1|2.5|0|-|
Rýže vařená|rýže, bílá rýže, rýže bílá vařená, dušená rýže, basmati, jasmínová rýže|180|130|2.7|27.8|0.3||0.4|0.1|0.1|0|-|
Rýže syrová|suchá rýže, rýže neuvařená, syrová rýže basmati|60|365|7.1|78.7|0.7||1.3|0.2|0.1|0.01|-|
Rýže natural vařená|hnědá rýže, celozrnná rýže, rýže natural|180|123|2.7|24|1||1.6|0.3|0.2|0.01|-|
Rýže natural syrová|hnědá rýže suchá|60|367|7.5|72.7|3.2||3.6|0.6|0.7|0.01|-|
Rýže parboiled vařená|parboiled rýže|180|123|2.9|25.2|0.4||0.9|0.1|0.1|0.01|-|
Těstoviny vařené|těstoviny, špagety, špagety vařené, makarony, penne, vrtule, kolínka, fusilli|200|158|5.8|29.1|0.9||1.8|0.2|0.6|0|-|
Těstoviny suché|těstoviny syrové, špagety suché, makarony suché, těstoviny neuvařené|80|371|13|71.5|1.5||3.2|0.3|2.7|0.01|-|
Těstoviny celozrnné vařené|celozrnné těstoviny, celozrnné špagety|200|159|5.8|26.9|1.5||4.6|0.2|0.8|0.01|-|
Těstoviny celozrnné suché|celozrnné těstoviny syrové|80|362|13.5|63|2.7||10.1|0.4|2.6|0.03|-|
Vaječné nudle vařené|nudle, široké nudle, fleky vařené, vaječné těstoviny|180|138|4.5|24|2.1||1.2|0.4|0.4|0.01|-|
Vaječné nudle suché|nudle do polévky, vaječné těstoviny suché|60|384|14.2|68|4.4||3.3|1.2|1.9|0.05|-|
Rýžové nudle vařené|rýžové nudle|180|108|1.8|23|0.2||1|0|0|0.05|-|
Rýžové nudle suché|rýžové nudle syrové|60|364|6|78.6|0.6||1.6|0.2|0.1|0.46|-|
Tortellini se sýrem (nevařené)|plněné těstoviny, tortelíny, ravioly|125|307|13.5|45.1|7.2||1.9|3.6|0.9|1.02||
Kuskus vařený|kuskus, couscous|180|112|3.8|21.8|0.2||1.4|0|0.1|0.01|-|
Kuskus suchý|kuskus syrový|60|376|12.8|72.4|0.6||5|0.1||0.03|-|
Bulgur vařený|bulgur|180|83|3.1|14.1|0.2||4.5|0|0.1|0.01|-|
Bulgur suchý|bulgur syrový|60|342|12.3|63.4|1.3||12.5|0.2|0.4|0.04|-|
Pohanka vařená|pohanka, pohanková kaše|180|92|3.4|17.2|0.6||2.7|0.1|0.9|0.01|-|
Pohanka suchá|pohanka syrová, pohanka loupaná|60|346|11.7|64.7|2.7||10.3|0.6||0.03|-|
Jáhly vařené|jáhly, jáhlová kaše, proso|180|119|3.5|22.4|1||1.3|0.2|0.1|0.01|-|
Jáhly suché|jáhly syrové, proso syrové|60|378|11|64.3|4.2||8.5|0.7||0.01|-|
Quinoa vařená|quinoa, kvinoa, merlík|180|120|4.4|18.5|1.9||2.8|0.2|0.9|0.02|-|
Quinoa suchá|quinoa syrová|60|368|14.1|57.2|6.1||7|0.7||0.01|-|
Kroupy vařené|kroupy, ječné kroupy, perličky|180|123|2.3|24.4|0.4||3.8|0.1|0.3|0.01|-|
Kroupy suché|kroupy syrové, ječné kroupy suché|60|352|9.9|62.1|1.2||15.6|0.2|0.8|0.02|-|
Špalda vařená|špalda, špaldové kernotto|180|127|5.5|22.5|0.8||3.9|||0.01|-|
Špalda suchá|špaldové zrno|60|338|14.6|59.5|2.4||10.7|0.4|6.8|0.02|-|
Krupice pšeničná suchá|krupice, dětská krupička, krupička|40|360|12.7|68.9|1.1||3.9|0.1||0|-|
Polenta suchá|kukuřičná krupice, polenta, kukuřičná mouka|50|370|7.1|75.5|1.8||3.9|0.2|1.6|0.02|-|
Ovesné vločky|vločky, ovesné vločky suché|50|379|13.2|57.6|6.5||10.1|1.1|1|0.01|-|
Ovesná kaše s vodou|ovesná kaše z vody, vločky vařené|250|71|2.5|10.3|1.5||1.7|0.3|0.3|0.01|-|
Kukuřičné lupínky|cornflakes, corn flakes, lupínky, cereálie|40|384|5.9|85.3|0.9||2.7|0.2|7.8|1.43|-|
Otrubové lupínky|celozrnné lupínky, bran flakes|40|328|9.9|62.2|2.1||18.3|0.4|18.6|1.35|-|
Müsli zapékané|müsli, musli, granola, müsli křupavé, musli zapékané|50|489|13.7|45|24.3||8.9|4|19.8|0.07|-|
Čokoládové cereálie|čokoládové kuličky, cereálie čokoládové|40|405|3.3|83.4|3.5||3.8|1|43.7|1.33|-|
Burizony neslazené|burizony, pufovaná rýže|20|402|6.3|88.1|0.5||1.7|0.1||0.01|-|
Pufovaná pšenice|pukance pšeničné, burizony pšeničné|20|364|14.7|75.2|1.2||4.4|0.2||0.01|-|
Müsli tyčinka mléčná|cereální tyčinka, müsli tyčinka|25|413|6.5|71.6|11||0.4|9.1|46|0.8|-|
Pšeničné otruby|otruby|10|216|15.6|21.7|4.2||42.8|0.6|0.4|0.01|-|
Pšeničné klíčky|obilné klíčky|10|360|23.1|38.6|9.7||13.2|1.7||0.03|-|
Brambory vařené|brambory, vařené brambory, loupané brambory|200|86|1.7|18.2|0.1||1.8|0|0.9|0.01|-|
Brambory vařené ve slupce|brambory na loupačku, nové brambory|200|87|1.9|18.3|0.1||1.8|0|0.9|0.01|-|
Brambory pečené bez tuku||200|93|2.5|18.9|0.1||2.2|0|1.2|0.03|-|
Brambory syrové|syrové brambory|200|77|2|15.4|0.1||2.1|0|0.8|0.01|-|
Bramborová kaše s mlékem a máslem|bramborová kaše, kaše bramborová, brambory šťouchané|250|113|1.9|15.3|4.2||1.5|2.6|1.4|0.79|-|
Bramborová kaše s mlékem bez másla|bramborová kaše dietní, kaše bez másla|250|83|1.9|16.1|0.6||1.5|0.3|1.5|0.76|-|
Hranolky smažené|hranolky, hranolky z fritézy, smažené hranolky|150|312|3.4|37.6|14.7||3.8|2.3|0.3|0.53|f|
Hranolky pečené v troubě|hranolky z trouby, pečené hranolky|150|158|2.8|23.6|5.5||2|0.8|0.4|0.81||
Bramborák|bramboráky, bramborová placka, cmunda|150|268|6.1|24.5|14.8||3.3|2.5|1.8|1.91|f|
Batáty pečené|batáty, sladké brambory pečené|180|90|2|17.4|0.1||3.3|0.1|6.5|0.09|-|
Batáty vařené|sladké brambory vařené|180|76|1.4|15.2|0.1||2.5|0|5.7|0.07|-|
Batáty syrové|sladké brambory syrové|180|86|1.6|17.1|0.1||3|0|4.2|0.14|-|
Rajče|cherry rajčata, rajčata, rajčátko, rajské jablíčko|120|18|0.9|2.7|0.2||1.2|0|2.6|0.01|-|
Rajčata žlutá|žlutá rajčata|80|15|1|2.3|0.3||0.7|0||0.06|-|
Okurka salátová|okurka, salátová okurka, okurka se slupkou|100|15|0.7|3.1|0.1||0.5|0|1.7|0.01|-|
Okurka loupaná|okurka bez slupky|100|10|0.6|1.5|0.2||0.7|0.1|1.4|0.01|-|
Paprika červená|paprika, červená paprika|100|26|1|3.9|0.3||2.1|0.1|3.9|0.01||
Paprika zelená|zelená paprika|100|20|0.9|2.9|0.2||1.7|0.1|2.4|0.01||
Paprika žlutá|žlutá paprika, kapie|100|27|1|5.4|0.2||0.9|0||0.01||
Paprika červená vařená|dušená paprika|100|28|0.9|5.5|0.2||1.2|0|4.4|0.01||
Mrkev|mrkev syrová, karotka|80|41|0.9|6.8|0.2||2.8|0|4.7|0.17|-|
Mrkev vařená|vařená mrkev, dušená mrkev, karotka vařená|150|35|0.8|5.2|0.2||3|0|3.5|0.14|-|
Baby karotka|malé mrkvičky|80|35|0.6|5.3|0.1||2.9|0|4.8|0.2|-|
Cibule|cibule syrová|50|40|1.1|7.6|0.1||1.7|0|4.2|0.01|b|
Cibule vařená|dušená cibule|50|44|1.4|8.8|0.2||1.4|0|4.7|0.01|b|
Cibule restovaná na oleji|smažená cibulka, osmažená cibule, cibulka|30|123|0.9|6.2|10.8||1.7|1.5||0.03|b|
Jarní cibulka|cibulka jarní, mladá cibulka|20|32|1.8|4.7|0.2||2.6|0|2.3|0.04|b|
Šalotka|šalotky|30|72|2.5|13.6|0.1||3.2|0|7.9|0.03|b|
Česnek|stroužek česneku|4|149|6.4|31|0.5||2.1|0.1|1|0.04||
Pórek|pór|80|61|1.5|12.3|0.3||1.8|0|3.9|0.05|b|
Pórek vařený|dušený pórek|100|31|0.8|6.6|0.2||1|0|2.1|0.03|b|
Hlávkový salát|salát, listový salát, salát hlávkový|60|13|1.4|1.1|0.2||1.1|0|0.9|0.01|-|
Ledový salát|salát ledový|60|14|0.9|1.8|0.1||1.2|0|1.8|0.03|-|
Římský salát|salát římský, little gem|60|17|1.2|1.2|0.3||2.1|0|1.2|0.02|-|
Listový salát zelený|dubáček, salátová směs|60|15|1.4|1.6|0.1||1.3|0|0.8|0.07|-|
Rukola|roketa|30|25|2.6|2|0.7||1.6|0.1|2|0.07|-|
Čekanka radicchio|čekanka, radicchio|50|23|1.4|3.6|0.2||0.9|0.1|0.6|0.06|-|
Endivie|salát endivie|50|17|1.2|0.2|0.2||3.1|0|0.2|0.06|-|
Zelí bílé|zelí, bílé zelí, hlávkové zelí|100|25|1.3|3.3|0.1||2.5|0|3.2|0.04|b|
Zelí bílé vařené|vařené zelí|150|23|1.3|3.6|0.1||1.9|0|2.8|0.02|b|
Zelí červené|červené zelí|100|31|1.4|5.3|0.2||2.1|0|3.8|0.07|b|
Zelí červené vařené|červené zelí dušené bez tuku|150|29|1.5|4.3|0.1||2.6|0|3.3|0.07|b|
Kysané zelí|zelí kysané, kyselé zelí|100|19|0.9|1.4|0.1||2.9|0|1.4|1.65|b|
Čínské zelí|pekingské zelí, zelí čínské|80|16|1.2|2|0.2||1.2|0|1.4|0.02|b|
Pak choi|bok choy|80|13|1.5|1.2|0.2||1|0|1.2|0.16|b|
Kimči|kimchi|80|15|1.1|0.8|0.5||1.6|0.1|0.8|1.25|bs|
Kapusta|kapusta syrová, hlávková kapusta|100|27|2|3|0.1||3.1|0|2.3|0.07|b|
Kapusta vařená|vařená kapusta|150|24|1.8|2.6|0.1||2.8|0||0.06|b|
Růžičková kapusta vařená|růžičková kapusta, kapustičky|150|36|2.5|4.5|0.5||2.6|0.1|1.7|0.05|b|
Růžičková kapusta syrová|kapustičky syrové|150|43|3.4|5.1|0.3||3.8|0.1|2.2|0.06|b|
Kadeřávek|kale, kapusta kadeřavá|50|35|2.9|0.3|1.5||4.1|0.2||0.13|b|
Kadeřávek vařený|vařený kadeřávek|100|36|2.9|1.3|1.2||4|0.2|1.2|0.04|b|
Květák vařený|květák, vařený květák|150|23|1.8|1.8|0.5||2.3|0.1|1.8|0.04|b|
Květák syrový|karfiol|150|25|1.9|3|0.3||2|0.1|1.9|0.07|b|
Brokolice vařená|brokolice, vařená brokolice|150|35|2.4|3.9|0.4||3.3|0.1|1.4|0.1|b|
Brokolice syrová|syrová brokolice|150|34|2.8|4|0.4||2.6|0.1|1.7|0.08|b|
Kedlubna|kedluben, kedlubna syrová|120|27|1.7|2.6|0.1||3.6|0|2.6|0.05|b|
Kedlubna vařená|dušená kedlubna|120|29|1.8|5.6|0.1||1.1|0|2.8|0.05|b|
Ředkvičky|ředkvička, ředkev|60|16|0.7|1.8|0.1||1.6|0|1.8|0.1||
Celer bulvový|celer, celer kořen|80|42|1.5|7.4|0.3||1.8|0.1|1.6|0.25|-|
Celer bulvový vařený|vařený celer|100|27|1|4.7|0.2||1.2|||0.15|-|
Řapíkatý celer|celer řapíkatý, celer stonky|80|14|0.7|1.4|0.2||1.6|0|1.3|0.2|-|
Petržel kořen (pastinák)|pastinák, petržel kořen|60|75|1.2|13.1|0.3||4.9|0.1|4.8|0.03|-|
Pastinák vařený|vařená petržel|100|71|1.3|13.4|0.3||3.6|0.1|4.8|0.03|-|
Petrželka|petrželová nať, petrželka zelená|5|36|3|3|0.8||3.3|0.1|0.8|0.14|-|
Pažitka|pažitka čerstvá|5|30|3.3|1.8|0.7||2.5|0.1|1.8|0.01|-|
Kopr čerstvý|kopr|5|43|3.5|4.9|1.1||2.1|0.1||0.15|-|
Bazalka čerstvá|bazalka|5|23|3.1|1|0.6||1.6|0|0.3|0.01|-|
Koriandr čerstvý|koriandr|5|23|2.1|0.9|0.5||2.8|0|0.9|0.12|-|
Červená řepa vařená|červená řepa, řepa|100|44|1.7|8|0.2||2|0|8|0.19|-|
Červená řepa syrová|řepa syrová|100|43|1.6|6.8|0.2||2.8|0|6.8|0.2|-|
Červená řepa sterilovaná|nakládaná řepa, řepa ve sklenici|100|65|0.8|15.5|0.1||0.8|0|11.1|0.37|-|
Špenát listový|čerstvý špenát, baby špenát|50|23|2.9|1.4|0.4||2.2|0.1|0.4|0.2|-|
Špenát vařený|dušený špenát bez tuku, vařený špenát|150|23|3|1.4|0.3||2.4|0|0.4|0.18|-|
Špenát mražený vařený|mražený špenát, špenátový protlak|150|34|4|1.1|0.9||3.7|0.2|0.5|0.24|-|
Mangold vařený|mangold|150|20|1.9|2|0.1||2.1|0|1.1|0.45|-|
Cuketa|cuketa syrová|150|17|1.2|2.1|0.3||1|0.1|2.1|0.02|-|
Cuketa vařená|dušená cuketa|150|15|1.1|1.7|0.4||1|0.1|1.7|0.01|-|
Lilek vařený|lilek, dušený lilek, baklažán|150|35|0.8|6.2|0.2||2.5|0|3.2|0|-|
Lilek syrový|baklažán syrový|150|25|1|2.9|0.2||3|0||0.01|-|
Dýně|dýně syrová, hokkaido syrová|150|26|1|6|0.1||0.5|0.1|2.8|0|-|
Dýně vařená|hokkaido, pečená dýně, dýně hokkaido|150|20|0.7|3.8|0.1||1.1|0|2.1|0|-|
Kukuřice vařená|kukuřice, vařená kukuřice, klas kukuřice|120|96|3.4|18.6|1.5||2.4|0.2|4.5|0||
Kukuřice sterilovaná|kukuřice z konzervy, kukuřice v plechovce|80|67|2.3|12.3|1.2||2|0.2|4.4|0.51||
Kukuřice mražená vařená|mražená kukuřice|80|81|2.5|16.9|0.7||2.4|0.1|3.1|0||
Hrášek vařený|hrášek, zelený hrášek, vařený hrášek|100|84|5.4|10.1|0.2||5.5|0|5.9|0.01|b|
Hrášek mražený vařený|mražený hrášek|100|78|5.2|9.8|0.3||4.5|0|4.4|0.18|b|
Hrášek sterilovaný|hrášek z konzervy|100|58|3|7.3|0.5||3.3|0.1|3.2|0.46|b|
Hrášek syrový|čerstvý hrášek|80|81|5.4|8.8|0.4||5.7|0.1|5.7|0.01|b|
Hrachové lusky|cukrový hrášek, lusky|80|42|2.8|4.9|0.2||2.6|0|4|0.01|b|
Zelené fazolky vařené|fazolky, fazolové lusky, zelené fazolky|150|35|1.9|4.7|0.3||3.2|0.1|3.6|0|b|
Zelené fazolky mražené vařené|mražené fazolky|150|28|1.5|3.5|0.2||3|0|1.9|0|b|
Zelené fazolky sterilované|fazolky z konzervy|100|21|1.1|2.3|0.4||1.9|0.1|1.4|0.67|b|
Chřest vařený|chřest, vařený chřest|120|22|2.4|2.1|0.2||2|0|1.3|0.04||
Chřest syrový|syrový chřest|120|20|2.2|1.8|0.1||2.1|0|1.8|0.01||
Artyčok vařený|artyčok|120|53|2.9|6.2|0.3||5.7|0.1|1|0.15||
Fenykl|fenykl hlíza|100|31|1.2|4.2|0.2||3.1|0.1|3.9|0.13|-|
Tuřín vařený|tuřín, vodnice|100|30|0.9|5|0.2||1.8|0|4|0.01|b|
Topinambury|jeruzalémský artyčok|100|73|2|15.8|0||1.6|0|9.6|0.01|b|
Žampiony|žampiony syrové, houby, pečárky|100|22|3.1|2.3|0.3||1|0.1|2|0.01|-|
Žampiony vařené|dušené žampiony, dušené houby, vařené houby|100|28|2.2|3.1|0.5||2.2|0.1|2.3|0.01|-|
Žampiony restované nasucho|opékané žampiony|100|26|3.6|2.2|0.3||1.8|0|0|0.03|-|
Žampiony sterilované|žampiony z konzervy|80|25|1.9|2.7|0.3||2.4|0|2.3|1.06|-|
Hlíva ústřičná|hlíva|100|33|3.3|3.8|0.4||2.3|0.1|1.1|0.04|-|
Lišky (houby)|lišky|100|32|1.5|3.1|0.5||3.8||1.2|0.02|-|
Shiitake vařené|shiitake, houževnatec|80|56|1.6|12.3|0.2||2.1|0.1|3.8|0.01|-|
Shiitake sušené|sušené houby shiitake|10|296|9.6|63.9|1||11.5|0.2|2.2|0.03|-|
Zázvor|zázvor čerstvý|5|80|1.8|15.8|0.8||2|0.2|1.7|0.03||
Chilli paprička|chilli, feferonka, pálivá paprička|10|40|1.9|7.3|0.4||1.5|0|5.3|0.02|s|
Kyselé okurky|nakládané okurky, okurka kyselá, okurky kvašáky, kvašené okurky, sterilované okurky, znojemské okurky|60|11|0.3|1.1|0.2||1.2|0.1|1.1|3.02|-|
Sušená rajčata|rajčata sušená|20|258|14.1|43.5|3||12.3|0.4|37.6|0.27|-|
Sušená rajčata v oleji|rajčata sušená v oleji|20|213|5.1|17.5|14.1||5.8|1.9||0.67|-|
Rajčata loupaná z konzervy|krájená rajčata, konzervovaná rajčata|200|16|0.8|1.6|0.2||1.9|0||0.29|-|
Drcená rajčata|rajčata drcená, passata hustá|150|32|1.6|5.4|0.3||1.9|0|4.4|0.47|-|
Rajčatové pyré|passata, rajčatový protlak řídký, rajská šťáva|100|38|1.6|7.1|0.2||1.9|0|4.8|0.07|-|
Zeleninová směs mražená vařená|mražená zelenina, zeleninová směs, zelenina vařená|150|65|2.9|8.7|0.1||4.4|0|3.1|0.09|b|
Mungo klíčky|klíčky, naklíčené mungo|50|30|3|4.1|0.2||1.8|0|4.1|0.01||
Olivy zelené|olivy|30|145|1|0.5|15.3||3.3|2|0.5|3.89|-|
Olivy černé|olivy zralé|30|116|0.8|4.4|10.9||1.6|2.3|0|1.84|-|
Kapary|nakládané kapary|10|23|2.4|1.7|0.9||3.2|0.2|0.4|5.87|-|
Coleslaw|salát coleslaw, zelný salát s majonézou|150|153|0.9|13|9.9||1.9|1.6|12.2|0.51|b|
Čočka vařená|čočka, vařená čočka|200|116|9|12.2|0.4||7.9|0.1|1.8|0.01|b|
Čočka suchá|čočka syrová|70|352|24.6|52.7|1.1||10.7|0.2|2|0.01|b|
Fazole červené vařené|fazole, červené fazole, vařené fazole|180|127|8.7|15.4|0.5||7.4|0.1|0.3|0.01|b|
Fazole červené z konzervy|fazole z plechovky, fazole konzervované, fazole sterilované|120|124|8|16|1.1||5.5|0.2|3.8|0.58|b|
Fazole bílé vařené|bílé fazole|180|139|9.7|18.8|0.3||6.3|0.1|0.3|0.01|b|
Fazole bílé suché|fazole suché, bílé fazole syrové|70|333|23.4|45.1|0.8||15.2|0.2|2.1|0.04|b|
Fazole černé vařené|černé fazole|180|132|8.9|15|0.5||8.7|0.1|0.3|0|b|
Fazole strakaté vařené|pinto fazole|180|143|9|17.2|0.7||9|0.1|0.3|0|b|
Fazole v tomatě|pečené fazole, baked beans|200|119|4.8|19|0.7||4.2|0.1|8.2||b|
Cizrna vařená|cizrna, vařená cizrna|180|164|8.9|19.8|2.6||7.6|0.3|4.8|0.02|b|
Cizrna z konzervy|cizrna v plechovce, sterilovaná cizrna|120|139|7|16.1|2.8||6.4|0.2|4|0.61|b|
Cizrna suchá|cizrna syrová|70|378|20.5|50.8|6||12.2|0.6|10.7|0.06|b|
Hrách vařený|hrách, půlený hrách vařený|200|118|8.3|12.8|0.4||8.3|0.1|2.9|0.01|b|
Hrách suchý|hrách syrový, půlený hrách|70|364|23.1|39.4|3.9||22.2|0.4|3.1|0.01|b|
Mungo fazole vařené|mungo|180|105|7|11.5|0.4||7.6|0.1|2|0.01|b|
Sójové boby vařené|sója, sójové boby|120|172|18.2|2.4|9||6|1.3||0|b|
Edamame|zelené sójové boby|120|121|11.9|3.7|5.2||5.2|0.6|2.2|0.01|b|
Tofu|tofu bílé, tofu natural, sójový sýr|100|144|17.3|0.5|8.7||2.3|1.3||0.04|-|
Tofu měkké|hedvábné tofu|100|61|7.2|1|3.7||0.2|0.5|0.7|0.02|-|
Tofu smažené|smažené tofu|80|270|18.8|5|20.2||3.9|2.9|2.7|0.04|f|
Hummus|humus, cizrnová pomazánka|50|237|7.8|9.5|17.8||5.5|2.6|0.6|1.06|b|
Cizrnová mouka|besan|30|387|22.4|47|6.7||10.8|0.7|10.8|0.16|b|
Miso pasta|miso|15|198|12.8|20|6||5.4|1|6.2|9.32|-|
Jablko|jablko se slupkou, jablka, jablíčko, jablek|150|52|0.3|11.4|0.2||2.4|0|10.4|0|-|
Jablko loupané|jablko bez slupky, oloupané jablko|140|48|0.3|11.5|0.1||1.3|0|10.1|0|-|
Jablko vařené|dušené jablko, jablka vařená|150|53|0.3|11.2|0.4||2.4|0.1|11|0|-|
Jablečné pyré neslazené|jablečná přesnídávka, jablečné pyré, přesnídávka|120|42|0.2|10.2|0.1||1.1|0|9.4|0.01|-|
Banán|banány|120|89|1.1|20.2|0.3||2.6|0.1|12.2|0|-|
Hruška|hrušky|170|57|0.4|12.1|0.1||3.1|0|9.8|0|-|
Pomeranč|pomeranče|150|47|0.9|9.3|0.1||2.4|0|9.3|0|-|
Mandarinka|mandarinky|75|53|0.8|11.5|0.3||1.8|0|10.6|0.01|-|
Klementinka|klementinky|75|47|0.8|10.3|0.1||1.7||9.2|0|-|
Grapefruit|grep, grapefruit růžový|150|42|0.8|9.1|0.1||1.6|0|6.9|0|-|
Citron|citrony, citrón|60|29|1.1|6.5|0.3||2.8|0|2.5|0.01|-|
Limetka|limeta, limetky|50|30|0.7|7.7|0.2||2.8|0|1.7|0.01|-|
Jahody|jahoda, čerstvé jahody|150|32|0.7|5.7|0.3||2|0|4.9|0|-|
Jahody mražené|mražené jahody|150|35|0.4|7|0.1||2.1|0|4.6|0.01|-|
Maliny|malina, čerstvé maliny|100|52|1.2|5.4|0.7||6.5|0|4.4|0|-|
Maliny mražené|mražené maliny|100|56|1.1|8.2|0.8||4.3|0.1|6.5|0.01|-|
Borůvky|borůvka, kanadské borůvky|100|57|0.7|12.1|0.3||2.4|0|10|0|-|
Borůvky mražené|mražené borůvky|100|51|0.4|9.5|0.6||2.7|0.1|8.4|0|-|
Ostružiny|ostružina|100|43|1.4|4.3|0.5||5.3|0||0|-|
Brusinky čerstvé|klikva, brusinky|50|46|0.5|8.4|0.1||3.6|0|4.3|0.01|-|
Rybíz červený|červený rybíz, rybíz, bílý rybíz|100|56|1.4|9.5|0.2||4.3|0|7.4|0|-|
Angrešt|srstka|100|44|0.9|5.9|0.6||4.3|0||0|-|
Bezinky|černý bez|50|73|0.7|11.4|0.5||7|0||0.01|-|
Třešně|třešeň, třešně čerstvé|150|63|1.1|13.9|0.2||2.1|0|12.8|0|-|
Višně|višeň|100|50|1|10.6|0.3||1.6|0.1|8.5|0.01|-|
Višně mražené|mražené višně|100|46|0.9|9.4|0.4||1.6|0.1|9|0|-|
Meruňky|meruňka|100|48|1.4|9.1|0.4||2|0|9.1|0|-|
Broskev|broskve|150|39|0.9|8|0.2||1.5|0|8|0|-|
Nektarinka|nektarinky|140|44|1.1|8.9|0.3||1.7|0|7.9|0|-|
Švestky|švestka, slívy, blumy, ryngle|100|46|0.7|10|0.3||1.4|0|9.9|0|-|
Hroznové víno|hrozny, víno hroznové, hrozen|150|69|0.7|17.2|0.2||0.9|0.1|15.5|0.01|-|
Meloun vodní|meloun, červený meloun|300|30|0.6|7.1|0.1||0.4|0|6.2|0|-|
Meloun cukrový|žlutý meloun, cantaloupe|200|34|0.8|7.3|0.2||0.9|0.1||0.04|-|
Meloun medový|honeydew|200|36|0.5|8.3|0.1||0.8|0|8.1|0.04|-|
Ananas|ananas čerstvý|150|50|0.5|11.7|0.1||1.4|0|9.8|0|-|
Kiwi|kivi|75|61|1.1|11.7|0.5||3|0|9|0.01|-|
Mango|manga|150|60|0.8|13.4|0.4||1.6|0.1|13.4|0|-|
Papája|papaya|150|43|0.5|9.1|0.3||1.7|0.1|7.8|0.02|-|
Granátové jablko|granátové jablko semínka|100|83|1.7|14.7|1.2||4|0.1|13.7|0.01|-|
Avokádo|avokáda, guacamole základ|100|160|2|1.8|14.7||6.7|2.1|0.7|0.02|-|
Fíky čerstvé|fík, fíky|100|74|0.8|16.3|0.3||2.9|0.1|16.3|0|-|
Kaki|persimon, tomel, kaki churma|170|70|0.6|15|0.2||3.6|0|12.5|0|-|
Liči|litchi|80|66|0.8|15.2|0.4||1.3|0.1|15.2|0|-|
Kdoule|kdoule syrová|90|57|0.4|13.4|0.1||1.9|0||0.01|-|
Rebarbora|rebarbora syrová|100|21|0.9|2.7|0.2||1.8|0.1|1.1|0.01|-|
Rozinky|hrozinky, rozinky světlé|20|301|3.3|76.7|0.2||3.3|0.1|65.7|0.06|-|
Korintky|rozinky korintky|20|290|3.4|72.6|0.2||4.4|0.1|62.3|0.11|-|
Datle sušené|datle|30|282|2.5|67|0.4||8|0|63.4|0.01|-|
Datle medjool|medjool|24|277|1.8|68.3|0.1||6.7||66.5|0|-|
Sušené švestky|švestky sušené|30|240|2.2|56.8|0.4||7.1|0.1|38.1|0.01||
Sušené meruňky|meruňky sušené|30|241|3.4|55.3|0.5||7.3|0|53.4|0.03|-|
Sušené fíky|fíky sušené|30|249|3.3|54.1|0.9||9.8|0.1|47.9|0.03|-|
Sušená jablka|křížaly, jablka sušená, jablečné křížaly|20|243|0.9|57.2|0.3||8.7|0.1|57.2|0.22|-|
Sušené hrušky|hrušky sušené|30|262|1.9|62.2|0.6||7.5|0|62.2|0.01|-|
Goji sušené|goji, kustovnice čínská|15|349|14.3|64.1|0.4||13|0|45.6|0.74|-|
Kandované ovoce|proslazené ovoce|15|322|0.3|81.1|0.1||1.6|0|80.7|0.24|-|
Kompot broskvový|broskvový kompot, broskve kompotované, kompot|150|72|0.5|17.2|0.2||1.2|0|14.7|0.01|-|
Kompot hruškový|hruškový kompot, hrušky kompotované|150|74|0.2|16.4|0.2||2.7|0|16.4|0.01|-|
Kompot ananasový ve šťávě|ananas z konzervy, ananasový kompot, ananas sterilovaný|100|60|0.5|14.3|0.1||1.3|0|14.3|0|-|
Kompot mandarinkový|mandarinky z konzervy, mandarinkový kompot|100|61|0.5|15.5|0.1||0.7|0|15.5|0.01|-|
Kompot višňový|višňový kompot, třešňový kompot, kompot třešňový|150|75|0.7|18.5|0.1||0.8|0||0.02|-|
Vlašské ořechy|ořechy, vlašský ořech, ořech|30|654|15.2|7|65.2||6.7|6.1|2.6|0.01|-|
Lískové ořechy|lískové oříšky, oříšky lískové, ořechy lískové|30|628|14.9|7|60.8||9.7|4.5|4.3|0|-|
Mandle|mandle neloupané|30|579|21.1|9.1|49.9||12.5|3.8|4.3|0|-|
Mandle pražené|pražené mandle|30|598|21|10.1|52.5||10.9|4.1|4.9|0.01||
Kešu|kešu ořechy, kešu oříšky|30|553|18.2|26.9|43.9||3.3|7.8|5.9|0.03|-|
Kešu pražené|pražené kešu|30|574|15.3|29.7|46.4||3|9.2|5|0.04||
Arašídy pražené|arašídy, buráky, burské oříšky, slané arašídy|30|587|24.4|12.9|49.7||8.4|7.7|4.9|0.01||
Arašídy syrové|buráky syrové|30|567|25.8|7.6|49.2||8.5|6.3|4.7|0.04|-|
Pistácie|pistácie pražené, pistáciové oříšky|30|572|21.1|18|45.8||10.3|5.6|7.7|0.01|-|
Para ořechy|para|20|659|14.3|4.2|67.1||7.5|16.1|2.3|0.01|-|
Makadamové ořechy|makadamie|30|718|7.9|5.2|75.8||8.6|12.1|4.6|0.01|-|
Pekanové ořechy|pekany|30|691|9.2|4.3|72||9.6|6.2|4|0|-|
Piniové oříšky|piniové semínko, pinie|15|673|13.7|9.4|68.4||3.7|4.9|3.6|0.01|-|
Kaštany pečené|kaštany, jedlé kaštany|80|245|3.2|47.9|2.2||5.1|0.4|10.6|0.01|-|
Kokos strouhaný|strouhaný kokos, kokos sušený|15|660|6.9|7.3|64.5||16.3|57.2|7.3|0.09|-|
Kokos čerstvý|dužina kokosu, kokosový ořech|40|354|3.3|6.2|33.5||9|29.7|6.2|0.05|-|
Slunečnicová semínka|slunečnice, slunečnicová semena|20|584|20.8|11.4|51.5||8.6|4.5|2.6|0.02|-|
Dýňová semínka|dýňová semena, dýňové semínko|20|559|30.2|4.7|49||6|8.7|1.4|0.02|-|
Sezamová semínka|sezam|10|573|17.7|11.6|49.7||11.8|7|0.3|0.03|-|
Lněná semínka|lněné semínko, len|10|534|18.3|1.6|42.2||27.3|3.7|1.6|0.07|-|
Chia semínka|chia|10|486|16.5|7.7|30.7||34.4|3.3||0.04|-|
Konopná semínka loupaná|konopné semínko, konopí|15|553|31.6|4.7|48.8||4|4.6|1.5|0.01|-|
Mák|mák setý, mák mletý|20|525|18|8.6|41.6||19.5|4.5|3|0.07|-|
Arašídové máslo|burákové máslo, arašídový krém|20|598|22.2|17.3|51.4||5|10.3|10.5|0.04|-|
Mandlové máslo|mandlový krém|20|614|21|8.5|55.5||10.3|4.2|4.4|0.02|-|
Kešu máslo|kešu krém|20|587|17.6|25.6|49.4||2|9.8||0.04|-|
Tahini|sezamová pasta, tahina|15|595|17|11.9|53.8||9.3|7.5|0.5|0.29|-|
Kuřecí prsa pečená bez kůže|kuřecí prsa, kuřecí prso, kuřecí prsíčko, kuřecí řízek přírodní|120|165|31|0|3.6||0|1|0|0.18|-|
Kuřecí prsa syrová bez kůže|kuřecí prsa syrová|150|120|22.5|0|2.6||0|0.6|0|0.11|-|
Kuřecí prsa grilovaná bez kůže|grilovaná kuřecí prsa, kuřecí steak|120|151|30.5|0|3.2||0|1|0|0.13|-|
Kuřecí prsa dušená bez kůže|dušená kuřecí prsa, kuřecí na páře|120|157|32.1|0|3.2||0|1|0|0.12|-|
Kuřecí prsa pečená s kůží|kuřecí prsa s kůží|130|197|29.8|0|7.8||0|2.2|0|0.18||
Kuře pečené s kůží|kuře, kuřete, kuřetem, pečené kuře, grilované kuře, kuřátko|150|239|27.3|0|13.6||0|3.8|0|0.21|m|
Kuře pečené bez kůže|kuře bez kůže, pečené kuře bez kůže|150|190|28.9|0|7.4||0|2|0|0.21|-|
Kuře vařené bez kůže|vařené kuře, kuřecí maso z polévky, vařené kuřecí maso|120|177|27.3|0|6.7||0|1.8|0|0.18|-|
Kuře syrové s kůží|syrové kuřecí maso, syrové kuře|150|215|18.6|0|15.1||0|4.3|0|0.18|m|
Kuřecí stehno pečené bez kůže|kuřecí stehno bez kůže|120|174|24.2|0|7.8||0|2.1|0|0.25|-|
Kuřecí stehno syrové s kůží|syrové kuřecí stehno|150|214|16.4|0.2|15.9||0|4.4|0|0.21|m|
Kuřecí stehno syrové bez kůže|syrové kuřecí stehno bez kůže|150|120|19.2|0|4.2||0|1.1|0|0.24|-|
Horní kuřecí stehno pečené s kůží|horní stehno, kuřecí stehenní řízek s kůží|120|232|23.3|0|14.7||0|4.1|0|0.26|m|
Horní kuřecí stehno pečené bez kůže|kuřecí stehenní řízek, vykostěné stehno|100|179|24.8|0|8.2||0|2.3|0|0.27||
Kuřecí palička pečená s kůží|paličky, kuřecí paličky, spodní stehno|80|191|23.4|0|10.2||0|2.7|0|0.31|m|
Kuřecí křídla pečená|kuřecí křídla, kuřecí křidýlka, křídla|120|254|23.8|0|16.9||0|5|0|0.24|m|
Mleté kuřecí maso syrové|kuřecí mleté maso, mleté kuřecí|120|143|17.4|0|8.1||0|2.3|0|0.15||
Mleté kuřecí maso opečené|restované mleté kuřecí|100|189|23.3|0|10.9||0|3.1|0|0.19||
Kuřecí játra dušená|kuřecí játra, kuřecí játrka|120|167|24.5|0.9|6.5||0|2.1|0|0.19|-|
Kuřecí játra opečená|restovaná kuřecí játra|120|172|25.8|1.1|6.4||0|2|0|0.23||
Kuřecí srdíčka vařená|kuřecí srdíčka, srdíčka|100|185|26.4|0.1|7.9||0|2.3||0.12|-|
Kuřecí žaludky vařené|kuřecí žaludky, žaludky|100|154|30.4|0|2.7||0|0.7|0|0.14|-|
Kuřecí stripsy smažené|kuřecí nugety, nugety, stripsy, kuřecí nugetky|120|240|14.6|13.2|13.6||1.7|2.4|0.6|1.32|f|
Slepice vařená bez kůže|slepice, slepičí maso|120|237|30.4|0|11.9||0|3.1|0|0.2||
Krůtí prsa pečená bez kůže|krůtí prsa|120|147|30.1|0|2.1||0|0.6|0|0.25|-|
Krůtí prsa syrová bez kůže|krůtí prsa syrová|150|114|23.7|0.1|1.5||0|0.3|0.1|0.28|-|
Krůtí stehno pečené bez kůže|krůtí stehno|120|165|27.7|0|6||0|1.8|0|0.26|-|
Krůta pečená s kůží|krůtí maso, krůta, pečená krůta|150|189|28.6|0.1|7.4||0|2.2|0|0.26||
Mleté krůtí maso syrové|krůtí mleté maso, mleté krůtí|120|150|18.7|0|8.3||0|2.2|0|0.17||
Mleté krůtí maso opečené|restované krůtí mleté|100|213|27.1|0|11.6||0|3|0|0.23||
Kachna pečená s kůží|kachní prsa, kachna, pečená kachna, kachní stehno|150|337|19|0|28.4||0|9.7|0|0.15|m|
Kachna pečená bez kůže|kachna bez kůže|120|201|23.5|0|11.2||0|4|0|0.16||
Husa pečená s kůží|husa, pečená husa, husí stehno|150|305|25.2|0|21.9||0|6.9|0|0.18|m|
Husa pečená bez kůže|husa bez kůže|120|238|29|0|12.7||0|4.6|0|0.19|m|
Bažant pečený|bažant|120|239|32.4|0|12.1||0|3.9|0|0.11||
Křepelka pečená|křepelka|100|227|25.1|0|14.1||0|4|0|0.13|m|
Vepřová pečeně|maso, vepřové, vepřové maso, pečené vepřové, vepřo, vepřová pečeně s tukem|120|248|27.1|0|14.7||0|5.4|0|0.15|m|
Vepřová pečeně libová|libové vepřové, vepřové libové pečené, vepřová kotleta pečená|120|209|28.6|0|9.6||0|3.5|0|0.14||
Vepřová kotleta syrová|vepřová kotleta, kotleta syrová, vepřová pečeně syrová|150|170|20.7|0|9||0|3|0|0.14||
Vepřová kotleta opečená|vepřový plátek, kotleta, vepřový steak|120|238|27.6|0|13.3||0|4.9|0|0.24||
Vepřová panenka pečená|vepřová panenka, panenka, panenská svíčková|120|143|26.2|0|3.5||0|1.2|0|0.14|-|
Vepřová panenka syrová|panenka syrová|150|109|20.9|0|2.2||0|0.7|0|0.13|-|
Vepřová krkovice pečená|krkovice, vepřová krkovička, krkovička|120|269|23.1|0|18.9||0|7|0|0.17|m|
Vepřová krkovice syrová|krkovice syrová|150|236|17.2|0|18||0|6.2|0|0.16|m|
Vepřová krkovice na grilu|grilovaná krkovice, krkovice grilovaná|120|259|25.6|0|16.6||0|6|0|0.17|m|
Vepřová plec pečená|vepřová plec, plecko, pečené plecko|120|292|23.3|0|21.4||0|7.9|0|0.17|m|
Vepřová plec pečená libová|libová plec|120|230|25.3|0|13.5||0|4.8|0|0.19|m|
Vepřová plec syrová|plecko syrové|150|236|17.2|0|18||0|6.2|0|0.16|m|
Vepřová plec syrová libová|libová plec syrová|150|148|19.6|0|7.1||0|2.5|0|0.19|-|
Vepřová kýta pečená|vepřová kýta, pečená kýta|120|273|26.8|0|17.6||0|6.5|0|0.15|m|
Vepřová kýta pečená libová|přírodní řízek, přírodní řízek vepřový, libová kýta|120|211|29.4|0|9.4||0|3.3|0|0.16||
Vepřová kýta syrová libová|kýta syrová, vepřový řízek syrový|150|136|20.5|0|5.4||0|1.9|0|0.14|-|
Vepřové koleno pečené|koleno, vepřové koleno, vepřová kolena|200|317|23.5|0|24||0|8.8|0|0.18|m|
Vepřový bůček syrový|bůček, vepřový bůček|100|518|9.3|0|53||0|19.3|0|0.08|m|
Vepřová žebra pečená|žebra, vepřová žebírka, žebírka, grilovaná žebra|150|361|20.9|0|30.9||0|9.2|0|0.23|m|
Mleté vepřové maso syrové|mleté vepřové, vepřové mleté maso|120|263|16.9|0|21.2||0|7.9|0|0.14|m|
Mleté vepřové maso opečené|restované mleté vepřové|100|297|25.7|0|20.8||0|7.7|0|0.18|m|
Vepřová játra dušená|vepřová játra, játra|120|165|26|3.8|4.4||0|1.4||0.12|-|
Vepřová játra syrová|játra syrová|150|134|21.4|2.5|3.6||0|1.2||0.22|-|
Vepřový jazyk vařený|vepřový jazyk|100|271|24.1|0|18.6||0|6.4|0|0.27|m|
Hovězí maso dušené|hovězí, hovězí maso, dušené hovězí, hovězí na kostky|120|230|28.4|0|12.4||0|4.9|0|0.15||
Hovězí maso dušené libové|libové hovězí|120|191|32.4|0|6.8||0|2.8|0|0.17|-|
Hovězí maso na guláš syrové|hovězí syrové, hovězí kližka na guláš, hovězí plec syrová|150|128|21.8|0.2|4.5||0|1.9|0|0.2|-|
Hovězí zadní dušené|hovězí zadní, hovězí plátek, dušený hovězí plátek|120|214|34|0|7.7||0|2.7|0|0.11|-|
Hovězí zadní syrové|hovězí zadní syrová, hovězí kýta syrová|150|121|23.6|0|2.9||0|1.1|0|0.14|-|
Hovězí pečeně|hovězí pečeně, roastbeef, rostbíf, rozbif|120|208|28.3|0|9.7||0|3.7|0|0.09||
Hovězí hrudí vařené|hovězí hrudí, vařené hovězí, hovězí maso vařené, hovězí maso z polévky|120|291|26.8|0|19.5||0|7.5|0|0.16|m|
Hovězí hrudí vařené libové|libové vařené hovězí, libové hovězí hrudí|120|205|33.3|0|7||0|2.6|0|0.14|-|
Hovězí kližka vařená|kližka, hovězí kližka|120|201|33.7|0|6.4||0|2.3|0|0.16|-|
Hovězí kližka syrová|kližka syrová|150|128|21.8|0|3.9||0|1.3|0|0.16|-|
Hovězí svíčková pečená|pravá svíčková, steak ze svíčkové|150|200|29|0|8.4||0|3.2|0|0.15||
Hovězí svíčková syrová|svíčková syrová, pravá svíčková syrová|150|153|22.1|0|6.5||0|2.4|0|0.14|-|
Hovězí roštěná na grilu|steak, hovězí steak, biftek, roštěná, striploin steak, steak z roštěné|150|264|26.4|0|16.8||0|6.6|0|0.14|m|
Mleté hovězí maso syrové (20 % tuku)|mleté hovězí, hovězí mleté maso, mleté hovězí tučné, hamburger syrový|120|254|17.2|0|20||0|7.6|0|0.17|m|
Mleté hovězí maso syrové (10 % tuku)||120|176|20|0|10||0|3.9|0|0.17||
Mleté hovězí maso syrové (5 % tuku)|libové mleté hovězí, tatarák bez oleje, tatarský biftek|120|137|21.4|0|5||0|2.2|0|0.17|-|
Mleté hovězí maso opečené (20 % tuku)|hovězí burger, hamburger maso, hamburgerové maso|100|246|24|0|15.9||0|6|0|0.21|m|
Mleté hovězí maso opečené (10 % tuku)|restované mleté hovězí|100|204|25.2|0|10.7||0|4.2|0|0.19||
Hovězí játra dušená|hovězí játra|120|191|29.1|5.1|5.3||0|2.9|0|0.2|-|
Hovězí srdce vařené|hovězí srdce|120|165|28.5|0.1|4.7||0|1.4|0|0.15|-|
Hovězí ledvinky vařené|ledvinky|120|158|27.3|0|4.7||0|1.4|0|0.24|-|
Hovězí jazyk vařený|hovězí jazyk|100|284|19.3|0|22.3||0|8.1|0|0.16|m|
Hovězí dršťky vařené|dršťky|120|94|11.7|2|4||0|1.4|0|0.17|-|
Hovězí v konzervě|hovězí konzerva, corned beef|80|250|27.1|0|14.9||0|6.2|0|2.24|m|
Telecí maso pečené i dušené|telecí, telecí maso, telecí pečeně, telecí na kostky|120|231|30.1|0|11.4||0|4.3|0|0.22||
Telecí maso dušené libové|libové telecí|120|188|34.9|0|4.3||0|1.3|0|0.23|-|
Telecí kýta pečená libová|telecí kýta|120|150|28.1|0|3.4||0|1.2|0|0.17|-|
Telecí kýta syrová libová|telecí syrové, telecí řízek syrový|150|107|21.3|0|1.8||0|0.5|0|0.16|-|
Telecí řízek přírodní|telecí plátek, telecí řízek nesmažený v trojobalu|120|183|33.2|0|4.6||0|1.3|0|0.19|-|
Jehněčí kýta pečená|jehněčí, jehněčí maso, jehněčí kýta, skopové|120|258|25.6|0|16.5||0|6.9|0|0.17|m|
Jehněčí kýta pečená libová|libové jehněčí|120|191|28.3|0|7.7||0|2.8|0|0.17|-|
Králík dušený|králík, králičí maso, dušený králík|120|206|30.4|0|8.4||0|2.5|0|0.09||
Králík pečený|pečený králík|120|197|29.1|0|8.1||0|2.4|0|0.12||
Králík syrový|králík syrové maso|150|136|20.1|0|5.5||0|1.7|0|0.1|-|
Zajíc dušený|zajíc, divoký králík|120|173|33|0|3.5||0|1.1|0|0.11|-|
Srnčí maso pečené|srnčí, jelení maso, zvěřina, daňčí maso, jelen|120|158|30.2|0|3.2||0|1.2|0|0.14|-|
Srnčí maso syrové|jelení maso syrové, zvěřina syrová|150|120|23|0|2.4||0|0.9|0|0.13|-|
Divočák pečený|kančí maso, divočák, kanec, divoké prase|120|160|28.3|0|4.4||0|1.3|0|0.15|-|
Šunka vepřová|šunka|50|106|16.7|0.3|3.7||0|1.1||2.6|-|
Šunka výběrová libová|šunka od kosti plátky, dušená šunka, vepřová šunka plátky|50|121|19.6|2.4|3.7||0|1.2|2.2|2.58|-|
Šunka kuřecí|kuřecí šunka, kuřecí prsní šunka|50|100|16.4|3.1|2.5||0|0.7|1.1||-|
Šunka krůtí|krůtí šunka, krůtí prsní šunka|50|110|15.4|2.7|4.2||0|1|1||-|
Uzené maso (krkovice, plec)|uzené, uzené maso, uzená krkovice, uzená plec|100|287|17.3|0.4|23.5||0|8.4||2.43|m|
Uzená kýta libová|libové uzené, šunka pečená|100|165|22|0.5|7.7||0|2.6|0|3.46|-|
Párek vepřový|párky, párek, vídeňské párky, párky jemné|100|269|12.8|0.2|23.7||0.1|8.7|0|2.04|m|
Párek vepřový a hovězí|frankfurtské párky, hot dog párek|100|278|9.8|4.9|24.3||0|7.2||2.53|m|
Párek krůtí|krůtí párky, drůbeží párky|100|223|12.2|3.8|17.3||0|4|1.2|2.28|m|
Párek kuřecí|kuřecí párky|100|223|15.5|2.7|16.2||0|3.9|2.7|2.57|m|
Klobása uzená|klobása, klobásy, uzená klobása|100|309|12|0.9|28.2||0|9.3|0.9|2.07|m|
Špekáček|buřt, špekáčky, buřty, vuřt|70|307|11.1|3.2|27.7||0|10.2|0|2.33|m|
Klobása na gril (vinná, bratwurst)|vinná klobása, bílá klobása, grilovací klobása, bratwurst|100|333|13.7|2.9|29.2||0|10|0|2.12|m|
Měkký salám|salám, gothaj, gothajský salám, junior salám, točený salám|50|308|15.2|5.5|24.6||0|9.3|4.4|2.4|m|
Trvanlivý salám|suchý salám, uherák, tvrdý salám, salám herkules, poličan, vysočina|30|425|21.7|1.2|37||0|13.1|1.2|4.73|m|
Mortadella|mortadela|40|311|16.4|3|25.4||0|9.5|0|3.12|m|
Špek|vepřový špek, špek na kostičky|20|748|5|0|80.5||0|29.4|0|6.71|m|
Slanina syrová uzená|slanina, anglická slanina, bacon|30|393|13.7|0|37.1||0|12.6|0|1.88|m|
Slanina opečená|opečená slanina, smažená slanina, křupavá slanina|20|468|33.9|1.7|35.1||0|12|0|4.21|m|
Játrová paštika|paštika, paštiky, játrová pomazánka|30|319|14.2|1.5|28||0|9.6||1.74|m|
Lančmít|luncheon meat, vepřová konzerva|60|334|12.5|2.1|30.3||0|10.8|0|3.22|m|
Losos pečený|losos, ryba, pečená ryba, pečený losos, losos chovaný, filet z lososa|150|206|22.1|0|12.3||0|2.4|0|0.15||
Losos syrový|syrový losos, losos sashimi|150|208|20.4|0|13.4||0|3|0|0.15||
Losos divoký pečený|divoký losos|150|182|25.4|0|8.1||0|1.3|0|0.14||
Pstruh pečený|pstruh, pečený pstruh, grilovaný pstruh|150|168|23.8|0|7.4||0|1.7|0|0.15|-|
Pstruh syrový|syrový pstruh|150|141|19.9|0|6.2||0|1.4|0|0.13|-|
Kapr pečený|pečený kapr|150|162|22.9|0|7.2||0|1.4|0|0.16|-|
Kapr syrový|syrový kapr|180|127|17.8|0|5.6||0|1.1|0|0.12|-|
Treska pečená|treska, pečená treska, rybí filé pečené|150|105|22.8|0|0.9||0|0.2|0|0.2|-|
Treska syrová|syrová treska, treska obecná|150|82|17.8|0|0.7||0|0.1|0|0.14|-|
Aljašská treska pečená|rybí filé, filé, aljašská treska|150|87|19.4|0|1||0|0.2|0|0.42|-|
Aljašská treska syrová|rybí filé syrové, filé syrové, mražené rybí filé|150|76|17.2|0|0.8||0|0.1|0|0.4|-|
Tuňák ve vlastní šťávě|tuňák ve vodě|80|86|19.4|0|1||0|0.2|0|0.62|-|
Tuňák v oleji okapaný|tuňák, tuňák z konzervy, tuňák v oleji, tuňák v rostlinném oleji|80|198|29.1|0|8.2||0|1.5|0|1.04||
Tuňák čerstvý pečený|tuňákový steak, tuňák steak|150|130|29.1|0|0.6||0|0.2|0|0.14|-|
Sardinky v oleji okapané|sardinky, sardinky v oleji|80|208|24.6|0|11.4||0|1.5|0|0.77||
Sardinky v tomatě|sardinky v rajčatové omáčce|80|185|20.9|0.4|10.4||0.1|2.7|0.4|1.03||
Makrela pečená|makrela, pečená makrela, grilovaná makrela|120|262|23.9|0|17.8||0|4.2|0|0.21||
Makrela syrová|syrová makrela|150|205|18.6|0|13.9||0|3.3|0|0.23||
Sleď pečený|sleď|120|203|23|0|11.6||0|2.6|0|0.29||
Sleď uzený|uzenáč, uzený sleď|80|217|24.6|0|12.4||0|2.8|0|2.29||
Sleď nakládaný|matjes, slaneček, nakládaný sleď|60|262|14.2|9.6|18||0|2.4|7.7|2.18||
Ančovičky v oleji okapané|ančovičky, sardelky, sardelová očka|10|210|28.9|0|9.7||0|2.2|0|9.17||
Candát pečený|candát|150|119|24.5|0|1.6||0|0.3|0|0.16|-|
Štika pečená|štika|150|113|24.7|0|0.9||0|0.2|0|0.12|-|
Okoun pečený|okoun|150|117|24.9|0|1.2||0|0.2|0|0.2|-|
Sumec pečený|sumec, sumeček|150|144|18.4|0|7.2||0|1.6|0|0.3|-|
Úhoř pečený|úhoř|120|236|23.6|0|14.9||0|3|0|0.16||
Tilápie pečená|tilápie, tilapie|150|128|26.1|0|2.6||0|0.9|0|0.14|-|
Mořský vlk pečený|mořský vlk, mořský okoun|150|124|23.6|0|2.6||0|0.7|0|0.22|-|
Platýs pečený|platýs, mořský jazyk|150|86|15.2|0|2.4||0|0.5|0|0.91|-|
Halibut pečený|halibut, platýs obrovský|150|111|22.5|0|1.6||0|0.4|0|0.21|-|
Mečoun pečený|mečoun|150|172|23.4|0|7.9||0|1.9|0|0.24|-|
Rybí prsty smažené|rybí prsty, rybí tyčinky|120|277|11|20.2|16.2||1.5|3.7|1.6|1.01|f|
Surimi|krabí tyčinky, surimi tyčinky|60|99|15.2|6.8|0.9||0|0.2|0|0.36||
Krevety vařené|krevety, kreveta|100|99|24|0.2|0.3||0|0.1||0.28|-|
Krevety syrové|syrové krevety|100|85|20.1|0|0.5||0|0.1|0|0.3|-|
Kalamáry smažené|smažené kalamáry, kalamáry|120|175|17.9|7.8|7.5||0|1.9||0.77|f|
Oliheň syrová|oliheň, kalamáry syrové, sépie|120|92|15.6|3.1|1.4||0|0.4|0|0.11|-|
Chobotnice vařená|chobotnice|100|164|29.8|4.4|2.1||0|0.5|0|1.15|-|
Slávky vařené|slávky, mušle, slávka jedlá|100|172|23.8|7.4|4.5||0|0.8||0.92|-|
Humr vařený|humr|100|89|19|0|0.9||0|0.2|0|1.22|-|
Kaviár|jikry|10|264|24.6|4|17.9||0|4.1|0|3.75||
Cukr krystal|cukr, bílý cukr, krupicový cukr|5|387|0|100|0||0|0|99.8|0|-|
Cukr moučka|moučkový cukr, práškový cukr|5|389|0|99.8|0||0|0|97.8|0.01|-|
Cukr třtinový hnědý|hnědý cukr, třtinový cukr|5|380|0.1|98.1|0||0|0|97|0.07|-|
Med|včelí med|20|304|0.3|82.2|0||0.2|0|82.1|0.01|-|
Džem|marmeláda, zavařenina, džem jahodový, povidla sladká|20|278|0.4|67.8|0.1||1.1|0|48.5|0.08|-|
Džem meruňkový|meruňková marmeláda, marmeláda meruňková|20|242|0.7|64.1|0.2||0.3|0|43.4|0.1|-|
Marmeláda pomerančová|pomerančová marmeláda|20|246|0.3|65.6|0||0.7|0|60|0.14|-|
Mléčná čokoláda|čokoláda, čokoláda mléčná|20|535|7.7|56|29.7||3.4|18.5|51.5|0.2|-|
Hořká čokoláda (70 % a víc)|hořká čokoláda, čokoláda hořká, tmavá čokoláda|20|598|7.8|35|42.6||10.9|24.5|24|0.05|-|
Hořká čokoláda (45 až 59 %)|čokoláda na vaření, hořká čokoláda 50 %|20|546|4.9|54.2|31.3||7|18.5|47.9|0.06|-|
Bílá čokoláda|čokoláda bílá|20|539|5.9|59|32.1||0.2|19.4|59|0.23|-|
Čokoláda s mandlemi|mléčná čokoláda s ořechy, oříšková čokoláda|20|526|9|47.2|34.4||6.2|17.7|43.9|0.18|-|
Čokoládová tyčinka s karamelem a oříšky|čokoládová tyčinka, tyčinka čokoládová|50|470|9.5|56.4|21||4.3|4.7|41.4|0.39|-|
Lískooříškový krém|nutella, čokoládová pomazánka, oříškový krém|20|539|5.4|57|29.7||5.4|28.4|54|0.1|-|
Kakao (prášek)|kakao neslazené, kakaový prášek, holandské kakao|5|228|19.6|20.9|13.7||37|8.1|1.8|0.05|-|
Arašídy v čokoládě|buráky v čokoládě, oříšky v čokoládě|30|519|13.1|45|33.5||4.7|14.6|37.6|0.1|-|
Rozinky v čokoládě|hrozinky v čokoládě|30|390|4.1|65.3|14.8||3.1|10.3|62.2|0.09|-|
Bonbony tvrdé|bonbony, bonbóny, cucavé bonbony, lízátko, hašlerky|5|394|0|98|0.2||0|0|62.9|0.1|-|
Želé bonbony|gumoví medvídci, gumové bonbony, želé|30|396|0|98.8|0||0.1|0|59|0.11|-|
Karamely|karamela, mléčné karamely|10|382|4.6|77|8.1||0|2.5|65.5|0.61||
Marshmallow|maršmelou, pěnové bonbony|20|318|1.8|81.2|0.2||0.1|0.1|57.6|0.2|-|
Chalva|halva, sezamová chalva|30|469|12.5|56|21.5||4.5|4.1||0.49|-|
Zmrzlina vanilková|zmrzlina, vanilková zmrzlina, smetanová zmrzlina|70|207|3.5|22.9|11||0.7|6.8|21.2|0.2|c|
Zmrzlina čokoládová|čokoládová zmrzlina|70|216|3.8|27|11||1.2|6.8|25.4|0.19|c|
Zmrzlina jahodová|jahodová zmrzlina, ovocná zmrzlina|70|192|3.2|26.7|8.4||0.9|5.2||0.15|c|
Zmrzlina jogurtová|mražený jogurt, jogurtová zmrzlina|70|127|3|21.6|3.6||0|2.3|19.9|0.16||
Nanuk vodový|vodová zmrzlina, ledňáček, ledová tříšť|60|79|0|19.2|0.2||0|0|13.7|0.02|-|
Nanuk v čokoládě|nanuk, zmrzlina v čokoládě|60|331|4.1|23.7|24.1||0.8|13.2|18.3|0.17|c|
Puding vanilkový z plnotučného mléka|puding, vanilkový puding, pudink|150|113|2.8|18.8|2.9||0.1|1.6|17.1|0.39|-|
Puding čokoládový z plnotučného mléka|čokoládový puding, čokoládový pudink|150|120|3.2|18.8|3.1||0.8|1.8|12|0.24|-|
Rýžová kaše (mléčná)|rýžová kaše, mléčná rýže, rýžový nákyp bez ovoce|200|108|3.2|18.1|2.1||0.3|1.2|11.6|0.24|-|
Ovocné želé|želé dezert, želatina s ovocem|120|60|1.2|14.2|0||0|0|13.5|0.19|-|
Čokoládová pěna|mousse, čokoládová mousse|100|225|4.1|15.5|16||0.6|9.2|14.8|0.1|c|
Javorový sirup|sirup javorový|20|270|0|67.4|0||0|0|59.9|0.02|-|
Agávový sirup|agáve|20|310|0.1|76.2|0.5||0.2|0|68|0.01|-|
Máslové sušenky|sušenky, sušenka, sušenky máslové, be-be|30|467|6.1|68.1|18.8||0.8|11.1|20.2|0.7|-|
Ovesné sušenky|sušenky ovesné|30|450|6.2|65.9|18.1||2.8|4.5|24.7|1.3|-|
Sušenky s kousky čokolády|cookies, čokoládové sušenky|30|492|5.1|63.4|24.7||2|8.1|32.9|0.78|-|
Kakaové sušenky s krémem|oreo, slepované sušenky|30|464|5.2|68.1|19.1||2.9|5.6|40.7|0.97||
Oplatky plněné|oplatky, oplatka, tatranka, vafle plněná|30|502|3.8|69|23.2||1.6|11.9|43|0.26||
Zázvorky|zázvorové sušenky, perníčky křehké|30|416|5.6|74.7|9.8||2.2|2.5|19.9|1.39|-|
Křehké máslové pečivo|shortbread, linecké neplněné|30|514|5.4|62.5|26.2||1.3|8.1|21.6|0.88|-|
Brownies|brownie|60|405|4.8|61.8|16.3||2.1|4.2|36.6|0.71|-|
Muffin borůvkový|muffin, borůvkový muffin|80|375|4.5|51.9|16.1||1.1|2.8|31.5|0.84|-|
Kobliha s marmeládou|kobliha, koblihy, koblížek|70|340|5.9|38.1|18.7||0.9|4.8|21.1|1.14|f|
Donut s polevou|donut, americká kobliha|60|421|6.1|45.8|22.7||2.1|9.5|22.8|0.79|f|
Jablečný závin|závin, štrúdl, jablečný štrúdl|120|274|3.3|38.9|11.2||2.2|2|25.8|0.34|-|
Cheesecake|tvarohový dort, sýrový dort|100|321|5.5|25.1|22.5||0.4|9.9|21.8|1.09|c|
Čokoládový dort s polevou|čokoládový dort, dort|100|389|3.5|50.6|20.1||2.2|5.9|40|0.87||
Piškotový korpus|piškot, piškotové těsto, piškotová roláda bez krému|60|290|5.4|60.5|2.7||0.5|0.8|36.7|1.56|-|
Věneček nebo větrník s krémem|větrník, věneček, zákusek, éclair|80|334|4.4|36.5|18.5||0.9|7.1|22.1|0.66|c|
Šneček se skořicí|skořicový šnek, skořicový závitek|80|372|6.2|48.5|16.4||2.4|3.1|31.7|0.76|-|
Listové těsto syrové|listové těsto|60|551|7.3|43.6|38.1||1.5|9.6|0.7|0.62|-|
Listové těsto upečené|listové pečivo|50|558|7.4|44.2|38.5||1.5|5.5|0.8|0.63|-|
Krekry|sušenky slané, slaný krekr, krekr|30|510|6.6|59|26.4||2.3|5.6|8.2|1.81|-|
Krekry sodové|saltine, sodové krekry|30|418|9.5|71.2|8.6||2.8|1.7|1.3|2.35|-|
Slané tyčinky a preclíky|tyčinky, slané tyčinky, preclíky, precle|30|384|10|77|2.9||3.4|0.4|2.2|3.1|-|
Bramborové lupínky|chipsy, brambůrky, čipsy, chips|30|532|6.4|50.7|34||3.1|3.4|0.3|1.32|f|
Tortillové chipsy|nachos, tortilla chips, kukuřičné chipsy|30|497|6.6|62.7|22.3||4.7|2.8|1.2|0.78|f|
Popcorn bez tuku|popcorn horkovzdušný|20|382|12|62.8|4.2||15.1|0.6||0.01|-|
Popcorn na oleji|popcorn, popcorn solený, popcorn z hrnce, popcorn v kině|30|500|9|47.2|28.1||10|4.9||2.21||
Rýžové chlebíčky|burizonové chlebíčky, rýžový chlebíček, pufované chlebíčky, racio|15|387|8.2|77.3|2.8||4.2|0.6|0.9|0.42|-|
Voda|pitná voda, minerálka, perlivá voda, voda z kohoutku|250|0|0|0|0||0|0|0|0.01|-|
Káva černá|káva, kafe, překapávaná káva, turek, americano|200|1|0.1|0|0||0|0|0|0.01|-|
Espresso|presso, ristretto|30|9|0.1|1.7|0.2||0|0.1|0|0.04|-|
Čaj černý|čaj, černý čaj, čaj bez cukru|250|1|0|0.3|0||0|0|0|0.01|-|
Čaj zelený|zelený čaj|250|1|0.2|0|0||0|0|0|0|-|
Čaj bylinkový|bylinkový čaj, bylinný čaj, ovocný čaj, mátový čaj|250|1|0|0.2|0||0|0|0|0|-|
Čaj heřmánkový|heřmánek, heřmánkový čaj|250|1|0|0.2|0||0|0|0|0|-|
Kakao s mlékem|kakao, horké kakao, kakao nápoj|250|77|3.5|9.7|2.3||1|1.4|9.7|0.11|-|
Pomerančový džus|džus, džus pomerančový, pomerančová šťáva|250|49|0.7|11.2|0.1||0.3|0|8.3|0.01|-|
Pomerančová šťáva čerstvá|fresh, čerstvý pomerančový džus|200|45|0.7|10.2|0.2||0.2|0|8.4|0|-|
Jablečný džus|jablečná šťáva, mošt, jablečný mošt, džus jablečný|250|46|0.1|11.1|0.1||0.2|0|9.6|0.01|-|
Hroznový džus|hroznová šťáva|250|60|0.4|14.6|0.1||0.2|0|14.2|0.01|-|
Ananasový džus|džus ananasový|250|53|0.4|12.7|0.1||0.2|0|10|0.01|-|
Rajčatový džus|rajčatová šťáva|250|17|0.8|3.1|0.3||0.4|0|2.6|0.03|-|
Mrkvová šťáva|mrkvový džus, mrkvový fresh|200|40|0.9|8.5|0.1||0.8|0|3.9|0.17|-|
Citronová šťáva|šťáva z citronu|15|22|0.3|6.6|0.2||0.3|0|2.5|0|-|
Zeleninový džus|zeleninová šťáva|200|22|0.9|3.4|0.3||0.5|0.1|2.8|0.42|-|
Kola|cola, coca cola, pepsi, kolový nápoj|250|42|0|10.4|0.2||0|0|9.9|0.01|-|
Limonáda citronová|limonáda, sprite, citronáda, malinovka|250|41|0.1|10.4|0||0|0|10.4|0.03|-|
Limonáda pomerančová|fanta, pomerančová limonáda|250|48|0|12.3|0||0|0||0.03|-|
Tonik|tonic|250|34|0|8.8|0||0|0|8.8|0.03|-|
Ginger ale|zázvorová limonáda|250|34|0|8.8|0||0|0|8.8|0.02|-|
Energetický nápoj|energy drink, red bull, semtex|250|62|0.4|15|0||0|0|13.8|0.12|-|
Kokosová voda|voda z kokosu|250|18|0.2|4.2|0||0|0|3.9|0.07|-|
Sójový nápoj neslazený|sójové mléko, sójový nápoj|250|33|2.9|1.2|1.6||0.5|0.2|0.4|0.09|-|
Mandlový nápoj neslazený|mandlové mléko, mandlový nápoj|250|15|0.4|1.1|1||0.2|0.1|0.8|0.18|-|
Rýžový nápoj|rýžové mléko|250|47|0.3|8.9|1||0.3|0|5.3|0.1|-|
Pivo světlé|pivo, ležák, dvanáctka|500|43|0.5|3.5|0||0|0|0|0.01|a|
Víno červené|víno, červené víno|150|85|0.1|2.6|0||0|0|0.6|0.01|a|
Víno bílé|bílé víno, prosecco suché, sekt suchý|150|82|0.1|2.6|0||0|0|1|0.01|a|
Víno růžové|růžové víno|150|83|0.4|3.8|0||0|0|3.8|0.01|a|
Víno dezertní sladké|portské, dezertní víno, vermut sladký|80|160|0.2|13.7|0||0|0|7.8|0.02|a|
Destilát 40 %|vodka, rum, slivovice, whisky, gin, tvrdý alkohol, panák, pálenka|40|231|0|0|0||0|0|0|0|a|
Kávový likér|likér|30|336|0.1|46.8|0.3||0|0.1|38.3|0.02|a|
Smetanový likér|baileys, vaječný koňak, krémový likér|30|327|2.8|20.9|15.7||0|9.7|19.8|0.23|ac|
Kečup|rajčatový kečup|20|101|1|27.1|0.1||0.3|0|21.3|2.27|-|
Hořčice|plnotučná hořčice, hořčice kremžská|10|60|3.7|1.8|3.3||4|0.2|0.9|2.76||
Sójová omáčka|sojovka, shoyu|10|53|8.1|4.1|0.6||0.8|0.1|0.4|13.73|-|
Worcesterová omáčka|worcester, worčestrová omáčka|5|77|0|19.2|0||0|0|10|3.25||
Barbecue omáčka|bbq omáčka|30|172|0.8|39.9|0.6||0.9|0|33.2|2.57||
Sriracha|chilli omáčka, pálivá omáčka|10|93|1.9|17|0.9||2.2||15.1|5.31|s|
Omáčka teriyaki|teriyaki|20|89|5.9|15.5|0||0.1|0|14.1|9.58|-|
Rybí omáčka|nam pla|5|35|5.1|3.6|0||0|0|3.6|19.63|-|
Pesto bazalkové|pesto, zelené pesto|20|426|5|4.4|42.4||1.7|7.4|1.9|2.5||
Rajčatová omáčka na těstoviny|boloňská omáčka bez masa, sugo, rajčatová omáčka|120|50|1.4|5.6|1.6||1.8|0.2|4.9|1.09|-|
Bešamel|bílá omáčka, bešamelová omáčka|80|147|3.8|9|10.6||0.2|2.9|4.4|0.89||
Sýrová omáčka|omáčka sýrová|60|197|10.3|5.4|14.9||0.1|8|0.2|1.23|c|
Křen nastrouhaný|křen, strouhaný křen|10|48|1.2|8|0.7||3.3|0.1|8|1.05|s|
Rajčatový protlak|protlak, rajský protlak|20|82|4.3|14.8|0.5||4.1|0.1|12.2|0.15|-|
Ocet|bílý ocet, lihový ocet|10|18|0|0|0||0|0|0|0.01|-|
Ocet jablečný|jablečný ocet|10|21|0|0.9|0||0|0|0.4|0.01|-|
Hladká mouka|mouka, pšeničná mouka, polohrubá mouka, hrubá mouka, mouka hladká|30|364|10.3|73.6|1||2.7|0.2|0.3|0.01|-|
Celozrnná pšeničná mouka|celozrnná mouka, grahamová mouka|30|332|9.6|61.4|1.9||13.1|0.4|1|0.01|-|
Žitná mouka|žitná mouka chlebová|30|349|10.9|63.6|1.5||11.8|0.2|1.1|0.01|-|
Rýžová mouka|mouka rýžová|30|366|6|77.7|1.4||2.4|0.4|0.1|0|-|
Kukuřičný škrob|škrob, maizena, škrobová moučka|10|381|0.3|90.4|0.1||0.9|0|0|0.02|-|
Droždí čerstvé|droždí, kvasnice|20|105|8.4|10|1.9||8.1|0.2|0|0.07|-|
Droždí sušené|sušené droždí, instantní droždí|7|325|40.4|14.3|7.6||26.9|1|0|0.13|-|
Želatina|želatina prášek, plátková želatina|10|335|85.6|0|0.1||0|0.1|0|0.49|-|
Paprika mletá|sladká paprika, mletá paprika|3|282|14.1|19.1|12.9||34.9|2.1|10.3|0.17||
Pepř černý mletý|pepř, černý pepř|1|251|10.4|38.7|3.3||25.3|1.4|0.6|0.05||
Kmín|kmín celý, drcený kmín|2|333|19.8|11.9|14.6||38|0.6|0.6|0.04|-|
Skořice mletá|skořice|2|247|4|27.5|1.2||53.1|0.3|2.2|0.03|-|
Kari koření|kari, curry|3|325|14.3|2.6|14||53.2|1.6|2.6|0.13||
Majoránka sušená|majoránka|1|271|12.7|20.3|7||40.3|0.5|4.1|0.19|-|
Sůl|soli, solí, jedlá sůl, kuchyňská sůl|2|0|0|0|0||0|0|0|96.89|-|
Vývar hovězí odtučněný|odtučněný vývar|300|13|2|1.2|0.1||0|0|0.5|0.49|-|
Vývar kuřecí|kuřecí vývar, vývar, čirá polévka, bujón, slepičí vývar, silný vývar|300|36|2.5|3.5|1.2||0|0.3|1.6|0.36|-|
Zeleninový vývar|vývar zeleninový|300|5|0.2|0.9|0.1||0|0|0.6|0.74|-|
Bujón z kostky|bujón v kostce, masox|300|3|0.2|0.2|0.1||0|0|0.2|0.65|-|
Kuřecí polévka s nudlemi z konzervy|nudlová polévka z konzervy|300|24|1.2|2.5|0.8||0.5|0.2|0|0.84|-|
Minestrone|italská zeleninová polévka|300|34|1.8|4.3|1||0.4|0.2||0.64||
Rajská polévka z konzervy|rajská polévka ze sáčku|300|32|0.7|7|0.2||0.5|0.1|4|0.47|-|
Pizza se sýrem|pizza margherita, margarita|300|266|11.4|31|9.7||2.3|4.5|3.6|1.5||
Pizza salámová|pizza, pizza se salámem, pizza pepperoni|300|282|11.7|29.7|11.9||2.3|5.1|3.3|1.71|m|
Hamburger s houskou|hamburger, burger|110|263|13.3|27.8|10.2||1.8|3.6|6|1.22||
Cheeseburger|hamburger se sýrem, čízburger|120|270|13.5|23.6|12.9||1.9|5.8|5.2|1.57||
Lasagne s masem|lasagne, lasaně|300|185|10.8|9.9|10.7||1.5|4.9|3.1|1.17||
Smažená rýže bez masa|smažená rýže, čínská rýže|250|174|4|31.7|3||1.1|0.5|0.6|0.97|f|
Gratinované brambory|zapékané brambory, francouzské brambory bez uzeniny|250|134|5.1|9.5|7.6||1.8|4.7||1.08||
Mléko polotučné (1,5 %)|mléko, mlíko, polotučné mléko, kravské mléko, trvanlivé mléko|250|46|3.3|4.9|1.5||0|0.9|4.9|0.11|-|o
Tvaroh polotučný|tvaroh, polotučný tvaroh, tvaroh v kostce|125|104|9.4|6.2|4.6||0|2.9|2|0.83|-|o
Tvaroh tučný|tučný tvaroh, plnotučný tvaroh|125|136|8.5|5.7|8.9||0|5.7|2.1|0.72|c|o
Zakysaná smetana 15 %|zakysaná smetana, zakysaná smetana klasik|50|163|2.7|4.4|15.3||0|8.7|1.6|0.16|c|o
Jogurt ovocný|ovocný jogurt, jahodový jogurt, jogurt s ovocem|150|96|3|14.8|2.7||0.2|1.8|11.7|0.11|-|o
Jogurt vanilkový|vanilkový jogurt|150|94|3.1|14.2|2.9||0|1.9|14.2|0.1|-|o
Tvarohový dezert ovocný|tvarohový krém, ovocný tvaroh, tvaroh s ovocem|130|135|7.1|17.1|4.1|5.2|0.2|2.6|10.6|||o
Kapučíno s polotučným mlékem|kapučíno, cappuccino|180|40|2.8|4.4|1.3||0|0.8|4.1|0.1|-|o
Latte s polotučným mlékem|latte, caffe latte, latte macchiato, káva latte|250|42|2.9|4.5|1.3||0|0.8|4.3|0.1|-|o
Káva s polotučným mlékem|káva s mlékem, bílá káva, kafe s mlékem|220|9|0.7|0.9|0.3||0|0.2|0.9|0.02|-|o
Vídeňská káva|káva se šlehačkou|200|45|0.4|0.4|4.7|5.8|0|2.9|0.4||c|o
Horká čokoláda z plnotučného mléka|horká čokoláda|200|130|3.8|8.7|8.3|10.3|1.4|4.7|7.3||-|o
Čaj s medem|slazený čaj, čaj s cukrem|260|13|0|3.5|0||0|0|3.2|0.01|-|o
Čaj s citronem a cukrem|čaj s citronem|260|13|0|3.5|0||0|0|3.1|0.01|-|o
Chléb pšenično-žitný (kmínový)|chléb, chleba, kmínový chléb, konzumní chléb, chléb šumava, krajíc chleba, černý chléb, chléb kváskový|60|234|7|44.8|0.9|1.1|4.8|0.1|0.4||-|o
Chléb žitný|žitný chléb, žitný kváskový chléb, celožitný chléb|60|223|7|40.7|1|1.2|7.6|0.1|0.7||-|o
Topinka smažená na sádle|topinka, topinky|80|339|7.1|45.6|12.1|15.2|4.8|4.5|0.5||f|o
Vánočka|mazanec, vánočka s rozinkami|60|364|7.9|55.5|11.6|14.5|1.9|6.2|16||-|o
Buchta s povidly|buchty, buchta|80|333|5.9|57.7|7.9|9.9|1.5|4.6|20.8||-|o
Buchta s tvarohem|tvarohová buchta, tvarohové buchty|80|296|8.2|44.1|8.9|11.2|1.1|5.2|12.4||-|o
Koláč s ovocem|ovocný koláč, bublanina, koláč|100|277|5.6|40.3|9.9|12.4|1.4|1.6|19||-|o
Koláč s tvarohem|tvarohový koláč, moravský koláč|80|310|8.1|44.4|10.6|13.3|1.1|6.2|14.6||-|o
Bábovka třená|bábovka, mramorová bábovka|70|372|7.1|48.1|16.6|20.7|1.3|2.6|23.3||-|o
Perník na plech|perník, perník s marmeládou|70|334|6.9|51.6|10.8|13.4|1.8|2|21.8||-|o
Linecké cukroví|linecké, vánoční cukroví, cukroví|20|479|5.8|56.2|25.3|31.6|1.8|14.3|22||c|o
Vanilkové rohlíčky|rohlíčky vanilkové, vanilkový rohlíček|15|570|7|52.7|36.9|46.2|2.1|18.3|18.1||c|o
Piškoty dětské|piškoty, dětské piškoty|20|382|10.9|71.5|5.2|6.5|1.2|1.6|38.2||-|o
Houskový knedlík|knedlík, knedlíky, houskové knedlíky, knedlík houskový|150|241|8.5|43.9|2.2|2.7|1.9|0.8|||-|o
Bramborový knedlík|bramborové knedlíky, knedlík bramborový|150|157|4.6|30.6|0.8|1|1.9|0.2|||-|o
Bramborové noky|noky, gnocchi, bramborové šišky, škubánky bez tuku|200|154|4.4|30.2|0.8|1|1.9|0.2|0.7||-|o
Halušky bez omáčky|halušky, bramborové halušky|250|144|4.5|27.5|0.8|1|1.8|0.2|0.5||-|o
Ovocné knedlíky s tvarohem a máslem|ovocné knedlíky, jahodové knedlíky, švestkové knedlíky, borůvkové knedlíky|350|189|5.3|25.9|6.8|8.5|1|4|8.9||c|o
Bramborová kaše z polotučného mléka s trochou másla|kaše z brambor méně tučná|250|92|2|15.7|1.9|2.4|1.5|1.2|1.5||-|o
Opékané brambory na oleji|pečené brambory, brambora pečená, brambory v troubě, opékané brambory, restované brambory, americké brambory|200|145|1.9|20.2|5.7|7.1|2|0.6|1|||o
Šťouchané brambory s cibulkou a máslem|šťouchané brambory, šťouchaný brambor|250|115|1.7|17.1|4|5|1.8|2.1||||o
Dušené zelí|zelí dušené, bílé zelí dušené, zelí jako příloha|150|83|1.6|9.3|3.7|4.6|2.8|1.4|7.3||b|o
Dušené červené zelí|červené zelí dušené, zelí červené dušené|150|90|1.7|11.5|3.8|4.7|2.3|1.4|8.6||b|o
Dušený špenát s česnekem|špenát, špenát dušený, špenát jako příloha|150|76|4.2|4.6|4|4.9|3.3|0.7|1.5|||o
Dušená rýže na cibulce|rýže dušená na oleji|180|152|2.6|27.9|2.7|3.4|0.5|0.3|0.3|||o
Rizoto s kuřecím masem a zeleninou|rizoto, kuřecí rizoto, rizoto s masem|350|149|8.5|18.9|3.5|4.4|1.2|0.7|0.8|||o
Čočka na kyselo|kyselá čočka|300|149|7.5|19.1|3.7|4.6|3.3|0.4|2.2||b|o
Hrachová kaše|kaše hrachová|250|153|9.3|16.1|2.2|2.8|9|0.3|||b|o
Kuba s houbami|houbový kuba, kuba|250|153|3.2|20.4|4.9|6.1|4.9|1.9|0.7|||o
Ovesná kaše s mlékem|ovesná kaše, vločková kaše, ovesná kaše z mléka|300|103|5.1|13.8|2.4||1.7|1|4.4|0.1|-|o
Krupicová kaše s máslem a kakaem|krupicová kaše, krupičná kaše, krupičková kaše, dětská kaše|300|108|4.4|14|3.7|4.6|0.8|2.3|||-|o
Krupicová kaše bez másla|krupicová kaše z mléka, krupička z mléka|300|88|4.3|14|1.4||0.4|0.9||0.1|-|o
Rýžová kaše domácí|rýže s mlékem, rýžová kaše z polotučného mléka|300|118|4.1|21.8|1.4|1.7|0.2|0.8|7.4||-|o
Jáhlová kaše s mlékem|jáhly s mlékem|300|111|4.6|17.5|1.9|2.4|1.4|0.9|||-|o
Müsli sypané|müsli, müsli s ovocem, müsli s ořechy|60|396|11.4|57.8|11|13.8|8.2|1.3|11.2||-|o
Müsli s polotučným mlékem|müsli s mlékem|250|130|5.3|17.7|3.7|4.6|1.9|1|6.3||-|o
Česnečka s bramborem|česnečka, česneková polévka|300|46|2.1|5.5|1.6|2|0.6|0.6|0.6|||o
Bramboračka|bramborová polévka, polévka bramborová|300|62|1.2|8.5|2.3|2.8|1.2|1.4|0.9|||o
Gulášová polévka|polévka gulášová, gulášovka|300|84|5.3|6.8|3.6|4.5|0.9|1.4|0.9|||o
Čočková polévka|polévka čočková, čočkovka|300|75|3.6|9|2.2|2.7|1.8|0.2|0.9||b|o
Hrachová polévka|hrachovka, polévka hrachová|300|88|4.1|8.3|2.7|3.3|4|0.3|1||b|o
Fazolová polévka|polévka fazolová|300|74|3.4|8.2|2.2|2.7|2.4|0.2|0.9||b|o
Zeleninová polévka|polévka zeleninová, zeleninovka|300|38|1|4.3|1.5|1.8|1.3|0.9|1.4|||o
Zelňačka s klobásou|zelňačka, zelná polévka, kapustnica|300|66|2.2|4.9|3.7|4.6|1.3|1.4|0.8||mb|o
Kulajda|koprová polévka s houbami|300|70|2.6|6.3|3.6|4.5|0.6|1.7|||c|o
Hovězí polévka s nudlemi a zeleninou|hovězí polévka, vývar s nudlemi|300|49|3.9|4.4|1.6|2|0.4|0.6|0.9||-|o
Kuřecí polévka s nudlemi domácí|kuřecí polévka, slepičí polévka, nudlová polévka, polévka s nudlemi|300|66|4.7|6.1|2.2|2.7|0.4|0.6|1.7||-|o
Krém z brokolice se smetanou|brokolicový krém, brokolicová polévka, květákový krém, květáková polévka|300|50|1.7|4.2|2.7|3.4|1.3|1.6|1.4||b|o
Dýňový krém|dýňová polévka, polévka z dýně|300|51|1.2|6.3|2.5|3.1|0.7|0.7|2.4|||o
Rajská polévka domácí s nudlemi|rajská polévka, rajčatová polévka, polévka rajská, rajská s těstovinami|300|60|1.3|8.6|2.1|2.6|0.9|0.2|3.6||-|o
Dršťková polévka|dršťkovka, dršťková|300|78|4.4|3.9|4.7|5.9|0.3|1.8|0.4||s|o
Svíčková omáčka bez masa a knedlíku|svíčková, svíčková omáčka, svíčková na smetaně omáčka|200|126|2.2|9.8|8.3|10.3|1.7|4.7|5.1||c|o
Svíčková s hovězím masem bez knedlíku|svíčková na smetaně, svíčková s masem|300|157|13.5|6.3|8.1|10.1|1.1|4|3.3||c|o
Kuřecí stehno pečené s kůží|kuřecí, kuřecí stehno, kuřecí stehna, kuřecí čtvrtka, kuřecí maso, kuřecí maso pečené|150|216|23.3|0|12.9||0|3.6|0|0.28|m|o
Mleté maso míchané syrové|mleté, mleté maso, mleté maso vepřové a hovězí, míchané mleté maso|120|258|17|0|20.6||0|7.7|0|0.15|m|o
Mleté maso míchané opečené|opečené mleté, opečené mleté maso, restované mleté maso|100|272|24.9|0|18.4||0|6.9|0|0.2|m|o
Makrela uzená|uzená makrela|100|287|26|0|19.4|24.3|0|4.6|0|||o
Hovězí guláš|guláš, maďarský guláš, hovězí gulášek|250|170|14.2|4.7|10.1|12.6|1.1|4|1.7|||o
Vepřový guláš|guláš z vepřového, guláš vepřový|250|201|11.8|4.6|14.4|18|1.1|4.3|1.7||m|o
Segedínský guláš|segedín, guláš segedínský|300|153|8|3.4|11.2|14.1|1.6|4|1.5||mcb|o
Rajská omáčka bez masa|rajská omáčka, rajská|200|89|2.1|12.2|3.4|4.3|1.4|2.1|7.4||-|o
Koprová omáčka|koprovka, koprová|200|122|2.8|8.1|8.8|11|0.2|5|||c|o
Houbová omáčka se smetanou|houbová omáčka, smetanovo-houbová omáčka, žampionová omáčka|150|99|2.7|4.5|8|10|0.7|4.5|2.2||c|o
Kuře na paprice bez přílohy|kuře na paprice, kuřecí na paprice, paprikáš|300|207|12.3|3.4|15.7|19.6|0.5|4.8|1.1||c|o
Kuřecí na kari se smetanou|kuřecí kari, kari s kuřetem, kuřecí curry|300|142|14.4|1.9|8|10|0.7|2.6|1.4||cs|o
Kuřecí nudličky na zelenině|kuřecí nudličky, kuřecí směs se zeleninou, kuřecí čína|300|113|12.5|3.8|4.7|5.8|1.1|0.6|2|||o
Kuřecí řízek smažený v trojobalu|kuřecí řízek, smažený kuřecí řízek, řízek z kuřete|150|262|18.7|13|14.2|17.7|0.7|2|0.9||f|o
Vepřový řízek smažený v trojobalu|řízek, vepřový řízek, smažený řízek, vídeňský řízek|150|272|17.3|13|16|20.1|0.7|2.8|0.9||f|o
Smažený sýr|smažák, smažený eidam, smažený hermelín|150|415|20.3|13.8|31.1|38.8|0.7|14|0.9||fc|o
Smažený květák|květák v trojobalu, smažený květák v trojobalu|200|195|4.9|14|12.7|15.8|2.3|1.6|2.1||fb|o
Smažený kapr|kapr, kapr smažený, kapr v trojobalu|180|264|16.1|12.5|15.9|19.9|0.7|2.3|0.8||f|o
Smažené rybí filé|rybí filé v trojobalu, smažená treska, smažená ryba|170|232|15.6|12.8|12.8|16.1|0.7|1.7|0.9||f|o
Smažené žampiony|žampiony v trojobalu|150|247|6.4|17.4|16.6|20.8|1.5|2.1|2.3||f|o
Sekaná pečená|sekaná, domácí sekaná, fašírka|120|289|18.6|5|21|26.2|0.3|7.8|1.1||m|o
Karbanátek smažený|karbanátek, karbanátky, smažený karbanátek, holandský řízek|120|314|20|9.1|21.2|26.5|0.6|6.3|1.5||fm|o
Boloňská omáčka s masem|boloňská omáčka, bolognese, boloňské ragú, ragú|200|161|8.8|4.7|11.5|14.4|1.3|3.8|3.1|||o
Špagety s boloňskou omáčkou|boloňské špagety, špagety bolognese, špagety s masem|400|160|7.5|14.9|7|8.8|1.5|2.3|2|||o
Špagety carbonara se smetanou|carbonara, špagety carbonara|350|199|9.3|19.7|8.4|10.5|1.2|3.7|0.9||cm|o
Těstoviny s tvarohem a máslem|nudle s tvarohem, sladké nudle s tvarohem|350|155|4.8|22.1|5|6.2|0.9|2.5|3.9||-|o
Nudle s mákem|makové nudle, škubánky s mákem|300|215|5|25.8|9.6|12|2.4|3.7|6.4||-|o
Zapečené těstoviny s uzeným masem|šunkofleky, zapékané těstoviny, šunkafleky|350|180|8.4|16.9|8|10|1.1|2.5||||o
Francouzské brambory s uzeninou|francouzské brambory, brambory zapečené s uzeninou|350|153|5|13.1|8.4|10.5|1.2|3.2|2||m|o
Plněný paprikový lusk bez omáčky|plněná paprika, plněné papriky, paprika plněná|200|155|9.1|6|9.9|12.4|0.9|3.7|1.4||m|o
Lečo s vejci|lečo, lečo s vajíčky, zeleninové lečo|300|86|3|3.7|6.2|7.7|1.5|1|2.9|||o
Lečo s klobásou|lečo s uzeninou|300|94|3.7|3.6|6.8|8.5|1.4|1.8|2.8||m|o
Kuskus se zeleninou|kuskusový salát, zeleninový kuskus|300|102|2.7|14.3|3.2|4|1.4|0.5|1.2|||o
Zapečená brokolice se sýrem|zapékaná brokolice, brokolice se sýrem, zapečený květák se sýrem|300|109|6.8|3.6|7.1|8.8|2.2|4.1|1.7||bc|o
Květákový mozeček|mozeček z květáku, květák s vejci|250|86|5|2.2|5.9|7.4|1.8|2.7|1.8||b|o
Tofu se zeleninou na oleji|tofu na zelenině, tofu se zeleninou|300|104|7.4|3.2|6.9|8.6|2|0.9||||o
Palačinky bez náplně|palačinky, palačinka|120|224|6.9|28|8.7|10.9|0.9|2.2|4.5|||o
Palačinky s marmeládou|palačinka s džemem, palačinky s džemem|170|236|5.5|36.8|6.8|8.5|0.9|1.7|14.2|||o
Palačinky s tvarohem|palačinka s tvarohem, tvarohové palačinky|200|196|7.3|24.5|7.3|9.1|0.6|2.3|7.2|||o
Lívance|lívanečky, lívanec|150|255|7|33.8|9.4|11.8|1|2|6.3|||o
Žemlovka s jablky|žemlovka|300|165|4.6|25.2|5|6.3|1.1|2.6|13.8||-|o
Zeleninový salát bez zálivky|zelenina na talíř, syrová zelenina|200|18|0.8|2.8|0.2||1.1|0|2.4|0.01||o
Zeleninový salát s olejovou zálivkou|zeleninový salát, míchaný salát, salát ze zeleniny, zeleninový salát s olejem, salát se zálivkou|200|59|0.8|2.7|4.9|6.2|1.1|0.7|2.3|||o
Šopský salát|šopák, řecký salát, salát se sýrem feta|300|74|2.4|3.2|5.7|7.1|0.9|1.9|2||c|o
Rajčatový salát s cibulí|salát z rajčat, rajčatový salát|200|47|0.8|4.8|2.5|3.1|1.1|0.3|4.4|||o
Okurkový salát bez oleje|okurkový salát, salát z okurky|200|22|0.5|4.3|0.1||0.6|0.1|4.2|0|-|o
Mrkvový salát s jablkem|mrkvový salát, strouhaná mrkev s jablkem|150|51|0.7|10.6|0.2||2.1|0|8.8|0.1|-|o
Zelný salát bez majonézy|zelný salát, salát ze zelí|150|51|1.1|6.1|1.9|2.4|2.3|0.2|5.8||b|o
Bramborový salát s majonézou|bramborový salát, vánoční salát|200|165|2.7|11|11.7|14.7|1.4|2|1.2|||o
Bramborový salát lehčí s jogurtem|bramborový salát bez majonézy, bramborový salát s jogurtem, dietní bramborový salát|250|77|2.5|12.8|1.2|1.5|1.4|0.5|1.7|||o
Vlašský salát|vlašák|100|253|4.6|7|22.5|28.1|1.1|4.8|2.1||m|o
Vajíčková pomazánka|vajíčkový salát, vaječná pomazánka, pomazánka z vajec|50|196|9.1|1.9|16.6|20.7|0.1|3.9|1.7|||o
Vajíčková pomazánka bez majonézy|lehká vaječná pomazánka, vaječná pomazánka s tvarohem|50|112|10.5|3.6|5.9|7.3|0.1|2|1.8|||o
Tvarohová pomazánka s pažitkou|tvarohová pomazánka, pažitková pomazánka, pomazánka z tvarohu|50|96|8.4|5.9|4.3|5.3|0.1|2.7|2.3||-|o
Tuňáková pomazánka s tvarohem|tuňáková pomazánka, pomazánka z tuňáka|50|78|14.3|3.3|0.8|1|0|0.3|1.1|||o
Budapešťská pomazánka|pomazánka budapešť|50|226|5.3|4.6|21|26.2|1|13|2.2||c|o
Tatarská omáčka|tatarka|30|382|0.8|1.6|41.2||0.6|6.5|1.2|1.87||o
Česneková pomazánka se sýrem|česneková pomazánka, sýrová pomazánka|50|356|15.3|2.7|32|40|0.1|13.4|1.1||c|o
Obložený chlebíček se šunkou a bramborovým salátem|obložený chlebíček, chlebíček, chlebíček se šunkou|100|168|7.9|18.4|6.4|8|1.3|1.3||||o
Tatarák z hovězího s vejcem|tatarák, tatarský biftek míchaný|150|146|18.9|0.9|6.7|8.4|0.3|2.7|0.4|||o
Svařené víno|svařák, svařené víno s cukrem|200|103|0.1|8.5|0||0|0|6.6|0.01|a|o
Milkshake s banánem|banánové mléko, banánový koktejl, ovocný koktejl, smoothie s mlékem|300|62|2.5|10.5|1.1||1|0.6|7.6|0.07||o
Smoothie z ovoce|smoothie, ovocné smoothie|250|61|0.7|13.2|0.4||1.7|0.1|9.6|0|-|o`;
