//! Original, editable example. It is created once and never reseeded over edits.
use lunita_application::{Result, WriteBatch};
use lunita_domain::{Category, Document, Id, Kind, Mark, Project, Status};
use std::collections::BTreeMap;

use super::library::initial;

const LIGHT: &str = "La primera vez que el faro se encendió sin que nadie estuviera dentro, Vera tenía nueve años y una certeza absoluta de que el mar sabía su nombre.

Ahora, veinte años después, volvía a verlo desde la cubierta del último transbordador. Tres destellos breves, uno largo y un silencio que duraba exactamente lo que tardaba su padre en liar un cigarrillo.

—Ese faro lleva apagado desde abril —dijo el barquero.

Vera bajó los prismáticos. El hombre seguía de espaldas, ocupado en desenredar un cabo que parecía llevar toda la vida enredado. No le había preguntado nada.

—¿Y quién lo enciende?

El barquero se encogió de hombros.

—Eso mismo me preguntó tu madre el día que se fue.

Una ráfaga de viento levantó la solapa de su abrigo. Dentro del bolsillo, el papel de la carta crujió como una hoja seca. Podía recitar de memoria las siete palabras escritas en el reverso de la fotografía.

Vuelve antes de que baje la marea.

En la orilla habían pintado de blanco las casitas de los pescadores. La de su madre conservaba la puerta azul, torcida sobre un gozne y con el número once sujeto por un solo clavo. Por alguna razón, aquella pequeña obstinación de la puerta le hizo más compañía que todas las luces del puerto.

Cuando la proa rozó el embarcadero, Vera se dio cuenta de que había estado contando los segundos. Llegó a veintitrés y esperó. Nada. Volvió a empezar.

El faro ya no estaba allí.";

struct Story {
    project: Project,
    bodies: BTreeMap<Id, Document>,
}

impl Story {
    fn scene(
        &mut self,
        parent: Id,
        title: &str,
        body: &str,
        synopsis: &str,
        label: &str,
        status: Status,
    ) -> Result<Id> {
        let id = self.project.add(parent, Kind::Text, title)?;
        let d = self.project.details_mut(id)?;
        d.synopsis = synopsis.into();
        d.label = label.into();
        d.status = status;
        self.bodies.insert(id, Document::from(body));
        Ok(id)
    }
}

pub(crate) fn story() -> Result<WriteBatch> {
    let mut book = Story {
        project: Project::new("La última marea")?,
        bodies: BTreeMap::new(),
    };
    book.project.set_goal(2400);
    let first = book
        .project
        .add(Id::MANUSCRIPT, Kind::Folder, "Parte I · La isla")?;
    let second = book
        .project
        .add(Id::MANUSCRIPT, Kind::Folder, "Parte II · La deriva")?;
    let third = book
        .project
        .add(Id::MANUSCRIPT, Kind::Folder, "Parte III · El regreso")?;
    book.project.details_mut(first)?.synopsis =
        "Una carta sin remite lleva a Vera a la isla de su infancia.".into();
    book.project.details_mut(second)?.synopsis =
        "Vera encuentra un mapa de la costa que solo se puede leer con la marea baja.".into();
    book.project.details_mut(third)?.synopsis =
        "Una última travesía para decidir qué recuerdos llevarse a casa.".into();
    let letter = book.scene(first,"La carta",
        "El sobre llevaba veinte años dando vueltas por el mundo. Había pasado por Lisboa, por un pueblo de la costa de Chile y por una oficina de correos de Nantes en la que alguien, con una paciencia extraordinaria, había escrito en tinta verde las seis direcciones de Vera.\n\nLa última era correcta. Lo encontró bajo la puerta de su apartamento un martes, al volver de la piscina, y lo abrió de pie, con el pelo todavía húmedo.\n\nDentro había una fotografía de la isla tomada desde un barco. En primer plano, tapando parte del objetivo, reconoció la punta del dedo índice de su madre. Le faltaba la mitad de la uña desde aquel verano en que se empeñó en construir una mesa.\n\nVera dejó la bolsa en el suelo y compró un billete de ida.",
        "Una fotografía llega a casa de Vera con veinte años de retraso. Una frase al dorso la obliga a hacer la maleta.","Vera",Status::Finished)?;
    let active=book.scene(first,"El faro dormido",LIGHT,
        "Vera regresa a la isla tras veinte años de ausencia. En mitad de la travesía, una señal imposible despierta un recuerdo de su infancia.","Misterio",Status::Draft)?;
    let details = book.project.details_mut(active)?;
    details.goal = 450;
    details.notes="Volver al ritmo de los destellos en la escena del muelle.\n\n¿Qué sabe el barquero sobre la madre de Vera?".into();
    let phrase = "Vuelve antes de que baje la marea.";
    let at = LIGHT[..LIGHT.find(phrase).unwrap()].chars().count();
    book.bodies.get_mut(&active).unwrap().format(
        at..at + phrase.chars().count(),
        Mark::Italic,
        true,
    );
    let house = book.scene(first,"La casa azul",
        "De todas las llaves del llavero, la más pequeña era la de la casa. Vera la encontró al tercer intento. Le bastó empujar la puerta con la rodilla, como le había enseñado su padre, para volver de golpe a los nueve años.\n\nEn el frutero de la cocina había tres limones frescos. La radio estaba encendida, a un volumen tan bajo que solo se oía la respiración de la locutora.\n\n—¿Mamá?\n\nNadie respondió. En el patio, una sábana blanca se hinchaba y se deshinchaba como una vela.",
        "En la casa cerrada hay señales de una vida reciente. Vera descubre que alguien sigue lavando las sábanas.","Vera",Status::Review)?;
    let port = book.scene(first,"Las voces del puerto",
        "Al amanecer, el mercado olía a cuerda mojada y a café. En cada puesto le ofrecieron una versión distinta de la desaparición. Su madre había embarcado rumbo al sur. Su madre vivía en la capital. Su madre jamás había abandonado la isla.\n\nSolo Inés guardó silencio. Le puso en la mano una moneda de dos caras y le señaló una mesa libre junto a los barcos.\n\n—Siéntate. Esto va para largo.",
        "Las historias de los vecinos se contradicen. Inés es la única que parece saber dónde empezar a buscar.","Isla",Status::Draft)?;
    let tide = book.scene(first,"Bajamar",
        "El agua se retiró sin ruido, dejando al descubierto una escalera de piedra en la que cada peldaño llevaba grabada una fecha. Vera se quitó los zapatos y bajó hasta que el frío le dolió en los huesos.\n\nEl último escalón era de ayer.",
        "La marea descubre la escalera que Vera creía haber inventado de niña.","Misterio",Status::Idea)?;
    let salt = book.scene(second,"El mapa de sal",
        "Inés desplegó el mantel sobre el suelo del almacén y lo sujetó por las esquinas con cuatro tarros de conserva. Las manchas de sal dibujaban una línea irregular, cerrada sobre sí misma.\n\n—Esta es la isla —dijo—. Y esto otro, lo que le falta.\n\nEl borde del mapa se deshacía bajo sus dedos.",
        "Inés enseña a Vera el mapa que su madre trazó sobre un mantel durante treinta inviernos.","Isla",Status::Draft)?;
    let flashes = book.scene(second,"Tres destellos",
        "Esperaron a oscuras en el espigón. A las dos y cuarto, la luz volvió a latir bajo la superficie. Esta vez, Vera contestó con la linterna del teléfono.\n\nEn las ventanas de todas las casas del pueblo se encendieron, una a una, las luces de las cocinas.",
        "Vera responde a la señal y el pueblo entero se despierta.","Misterio",Status::Idea)?;
    let shore = book.scene(third,"La otra orilla",
        "Esta vez el transbordador la esperaba a ella. Inés había dejado una bolsa de limones en el asiento de popa y, entre los limones, una fotografía nueva.\n\nVera la guardó sin darle la vuelta.",
        "Una despedida en el mismo muelle y una nueva fotografía para el viaje.","Vera",Status::Idea)?;
    let people = book.project.add(Id::RESEARCH, Kind::Folder, "Personajes")?;
    let vera = book.scene(people,"Vera Solís","Restauradora de fotografías. Cuenta los segundos cuando algo le da miedo. Guarda las entradas de cine entre las páginas del diccionario de su padre.","Protagonista. Vuelve a la isla a los veintinueve años.","Personaje",Status::Draft)?;
    let ines = book.scene(people,"Inés","Tiene un puesto de café en el mercado y conoce los nombres de todos los barcos que han atracado en el puerto desde el invierno del 83.","Amiga de la madre de Vera.","Personaje",Status::Draft)?;
    let threads = book
        .project
        .add(Id::RESEARCH, Kind::Folder, "La isla y sus secretos")?;
    let island = book.scene(threads,"Mapa de la isla","El faro queda al norte. El puerto y el mercado miran al este. En bajamar se puede caminar desde el espigón hasta las escaleras de la playa.","Orientación y distancias a pie.","Lugar",Status::Idea)?;
    let boatman = book.scene(people, "El barquero",
        "Lleva el transbordador desde hace treinta años. El verano en que desapareció la madre de Vera hizo un viaje que jamás anotó en su diario de a bordo.",
        "Es la primera persona que reconoce a Vera al volver a la isla.", "Testigo", Status::Idea)?;
    let light = book.scene(threads, "La luz sumergida",
        "Tres destellos breves y uno largo. Repetir el ritmo de la señal bajo la superficie del agua.",
        "Una luz en un faro abandonado cambia el rumbo de la búsqueda.", "Misterio", Status::Draft)?;
    let photo = book.scene(
        threads,
        "Las fotografías",
        "La primera foto pone en marcha el viaje. La segunda viaja en la bolsa de limones.",
        "Dos fotografías enmarcan la historia, pero solo una se da la vuelta.",
        "Hilo familiar",
        Status::Idea,
    )?;
    let p = &mut book.project;
    let d = p.details_mut(vera)?;
    d.label = "Protagonista".into();
    d.synopsis="Restauradora de fotografías. A los veintinueve años, Vera vuelve a la isla donde creció para averiguar qué le ocurrió a su madre.".into();
    d.notes="Quiere una respuesta que pueda tocar. Cuenta los segundos cuando tiene miedo. Al final tendrá que decidir si da la vuelta a la última fotografía.".into();
    p.details_mut(ines)?.label = "Aliada".into();
    p.details_mut(ines)?.notes =
        "Protege a Vera y, al mismo tiempo, la promesa que hizo a su madre.".into();
    p.details_mut(boatman)?.notes =
        "Reconoce la señal del faro, aunque insiste en que lleva meses apagado.".into();
    p.details_mut(island)?.label = "Costa norte".into();
    p.details_mut(island)?.notes =
        "En bajamar se puede caminar desde el espigón hasta las escaleras de la playa.".into();
    p.details_mut(light)?.notes="Al principio la señal parece una llamada. Al responder, Vera descubre que todos la estaban esperando.".into();
    p.details_mut(photo)?.notes =
        "Cerrar la historia cuando Vera guarde la segunda foto sin mirarla.".into();
    for (id, category, scenes) in [
        (
            vera,
            Category::Character,
            &[letter, active, house, port, tide, salt, flashes, shore][..],
        ),
        (ines, Category::Character, &[port, salt, flashes, shore]),
        (boatman, Category::Character, &[active, shore]),
        (
            island,
            Category::Place,
            &[active, port, tide, salt, flashes],
        ),
        (light, Category::Plot, &[active, tide, flashes]),
        (photo, Category::Plot, &[letter, active, shore]),
    ] {
        p.set_category(id, Some(category))?;
        for &scene in scenes {
            p.link_scene(id, scene, true)?;
        }
    }
    initial(book.project, active, book.bodies)
}
