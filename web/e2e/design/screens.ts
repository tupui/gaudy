// The boards of the design canvas (AGENTS.md, Design), one row per flow: the
// file's name on the canvas, its title, and the phone's boards at 390 px.
// capture.ts brings each one up in the running page; boards.ts lays them out.

export type Board = { name: string; title: string; phone?: boolean };

const phone = (name: string, title: string): Board => ({ name, title: `${title}, phone`, phone: true });

export const ROWS: { id: string; title: string; boards: Board[] }[] = [
  {
    id: 'arrive',
    title: 'Arrive',
    boards: [
      { name: 'Splash', title: 'Splash' },
      { name: 'SplashEnd', title: 'Splash, the drop is over' },
      phone('SplashPhone', 'Splash'),
      { name: 'SocialCard', title: 'Social card, what a shared link shows' },
    ],
  },
  {
    id: 'find',
    title: 'Find an address',
    boards: [
      { name: 'Feed', title: 'FEED' },
      { name: 'FeedPaused', title: 'FEED, paused' },
      { name: 'HuntPlaces', title: 'Hunt: where the word goes' },
      { name: 'HuntRunning', title: 'Hunt: running' },
      { name: 'HuntFound', title: 'Hunt: found' },
      { name: 'HuntTaken', title: 'Hunt: the word is taken' },
      phone('FeedPhone', 'FEED'),
      phone('HuntPlacesPhone', 'Where the word goes'),
      phone('HuntFoundPhone', 'Found'),
    ],
  },
  {
    id: 'buy',
    title: 'Buy a G account',
    boards: [
      { name: 'Card', title: 'Card, no wallet yet' },
      { name: 'CardWallet', title: 'Card, wallet connected' },
      { name: 'CardName', title: 'Card, the name to sign' },
      { name: 'CardReady', title: 'Card, ready to pay' },
      { name: 'CardSending', title: 'Card, payment sent' },
      { name: 'Bought', title: 'YOURS, right after paying' },
      phone('CardPhone', 'Card'),
      phone('BoughtPhone', 'YOURS'),
    ],
  },
  {
    id: 'contract',
    title: 'Buy a C contract',
    boards: [
      { name: 'CardContract', title: 'Card of a contract' },
      { name: 'BoughtContract', title: 'YOURS, a contract' },
    ],
  },
  {
    id: 'stop',
    title: 'A sale that stops',
    boards: [
      { name: 'Refused', title: 'Refused in the wallet' },
      { name: 'NoSignal', title: 'No answer, TRY AGAIN' },
      { name: 'Stops', title: 'Every way a sale stops' },
    ],
  },
  {
    id: 'own',
    title: 'Come back to what you own',
    boards: [
      { name: 'YoursNoWallet', title: 'YOURS, no wallet' },
      { name: 'YoursEmpty', title: 'YOURS, nothing bought, the wallet pressed' },
      { name: 'Yours', title: 'YOURS' },
      { name: 'YoursCard', title: 'One of yours' },
      phone('YoursPhone', 'YOURS'),
      phone('ReceiptPhone', 'Receipt'),
    ],
  },
  {
    id: 'gallery',
    title: 'Look around the gallery',
    boards: [
      { name: 'Gallery', title: 'GALLERY' },
      { name: 'GalleryFilter', title: 'GALLERY, one crew' },
      { name: 'GalleryCard', title: 'One NFT of the gallery' },
      phone('GalleryPhone', 'GALLERY'),
    ],
  },
  {
    id: 'help',
    title: 'Get help',
    boards: [{ name: 'Help', title: 'Help' }, phone('HelpPhone', 'Help')],
  },
];

export const BOARDS = ROWS.flatMap((row) => row.boards);
